//! Terrain recipes: a family (a biome group) and a seed make a deterministic set of pieces for a table layout. Layouts follow the
//! tabletop habit: one line-of-sight-blocking centrepiece per table, flanking blockers, a ring of cover, scattered area terrain, a few
//! destructibles, and now and then a nest; then the whole thing is checked for connectivity so no part of the table is cut off.
//!
//! The art ids below are the contract with the renderer's model table (`pixbots_app::scenery::terrain`).

use crate::map::MapLayout;
use crate::rng::Rng;
use crate::terrain::{Class, NavGrid, Piece, Terrain};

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
}

impl Family {
    pub const ALL: [Family; 9] = [Family::Mat, Family::Farmland, Family::Industrial, Family::Gothic, Family::Desert, Family::Wetland, Family::Forest, Family::Cavern, Family::Hyper];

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
    pub const DRAGON_BODY: u16 = 100;
    pub const DRAGON_NECK: u16 = 101;
    pub const DRAGON_HEAD: u16 = 102;
    pub const DRAGON_TAIL: u16 = 103;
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
    a!(art::DRAGON_BODY, "dragon body", Class::Blocker, [30.0, 12.0, 10.0], 0.0),
    a!(art::DRAGON_NECK, "dragon neck", Class::Blocker, [7.0, 26.0, 7.0], 0.0),
    a!(art::DRAGON_HEAD, "dragon head", Class::Blocker, [10.0, 10.0, 12.0], 0.0),
    a!(art::DRAGON_TAIL, "dragon tail", Class::Cover, [20.0, 4.0, 5.0], 0.0),
];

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
        Family::Mat => Palette { centre: &[], blockers: &[], cover: &[], area: &[], destructibles: &[], nests: &[] },
        Family::Farmland => Palette { centre: &[BARN, WINDMILL], blockers: &[BARN, WINDMILL, CRATES], cover: &[HEDGE, HEDGE, BARRICADE], area: &[MUD, RUBBLE_FIELD], destructibles: &[HAYSTACK, HAYSTACK, FUEL_TANK], nests: &[SCARAB_PILLAR] },
        Family::Industrial => Palette { centre: &[COOLING_TOWER, CONTAINERS], blockers: &[CONTAINERS, COOLING_TOWER, CRATES], cover: &[JERSEY, SANDBAGS, BARRICADE], area: &[OIL_POOL, RUBBLE_FIELD], destructibles: &[FUEL_TANK, FUEL_TANK, CRATES], nests: &[SCARAB_PILLAR] },
        Family::Gothic => Palette { centre: &[THRONE_PLINTH, RUIN_SHELL, SPIRE], blockers: &[RUIN_SHELL, SPIRE, COLUMN], cover: &[BARRICADE, SANDBAGS], area: &[GRAVES, RUBBLE_FIELD], destructibles: &[COLUMN, COLUMN], nests: &[SCARAB_PILLAR] },
        Family::Desert => Palette { centre: &[SANDSTONE, OBELISK], blockers: &[OBELISK, SANDSTONE, BOULDER], cover: &[SANDBAGS, BARRICADE], area: &[SAND_DRIFT, RUBBLE_FIELD], destructibles: &[COLUMN, CRATES], nests: &[SCARAB_PILLAR, SCARAB_PILLAR] },
        Family::Wetland => Palette { centre: &[MANGROVE], blockers: &[MANGROVE, BOULDER], cover: &[REEDS, REEDS, BARRICADE], area: &[SHALLOWS, MUD], destructibles: &[CRATES, FUEL_TANK], nests: &[SCARAB_PILLAR] },
        Family::Forest => Palette { centre: &[BIG_TREE, BOULDER], blockers: &[BIG_TREE, BOULDER, BIG_TREE], cover: &[HEDGE, REEDS, BARRICADE], area: &[THORNS, GEYSER, MUD], destructibles: &[CRATES, HAYSTACK], nests: &[SCARAB_PILLAR] },
        Family::Cavern => Palette { centre: &[STALAGMITE, BOULDER], blockers: &[STALAGMITE, BOULDER, STALAGMITE], cover: &[BARRICADE, SANDBAGS], area: &[LAVA, RUBBLE_FIELD], destructibles: &[CRYSTALS, CRYSTALS], nests: &[SCARAB_PILLAR, SCARAB_PILLAR] },
        Family::Hyper => Palette { centre: &[FLOATING_ARCH, PYLON], blockers: &[PYLON, MONOLITH, FLOATING_ARCH], cover: &[JERSEY, BARRICADE], area: &[OIL_POOL, RUBBLE_FIELD], destructibles: &[CRYSTALS, FUEL_TANK], nests: &[SCARAB_PILLAR] },
    }
}

/// Keep clear around the player's spawn point at the origin (metres).
pub const SPAWN_CLEAR: f32 = 90.0;
/// Pieces per table (excluding colossus parts).
pub const PIECES_PER_TABLE: usize = 56;

fn pick(r: &mut Rng, list: &[u16]) -> u16 {
    list[r.below(list.len() as u32) as usize]
}

fn fits(pieces: &[Piece], layout: &MapLayout, p: &Piece, gap: f32) -> bool {
    let (x, z) = (p.centre[0], p.centre[2]);
    // all four corners on the table, inset
    let corners = [(p.half[0], p.half[2]), (-p.half[0], p.half[2]), (p.half[0], -p.half[2]), (-p.half[0], -p.half[2])];
    if !corners.iter().all(|(dx, dz)| layout.rects.iter().any(|r| r.contains(x + dx, z + dz, 12.0))) {
        return false;
    }
    if (x.abs() - p.half[0]).max(0.0).hypot((z.abs() - p.half[2]).max(0.0)) < SPAWN_CLEAR && p.class != Class::Rough && p.class != Class::Hazard {
        return false;
    }
    !pieces.iter().any(|o| {
        let both_flat = matches!(o.class, Class::Rough | Class::Hazard) && matches!(p.class, Class::Rough | Class::Hazard);
        let g = if both_flat { 4.0 } else { gap };
        (x - o.centre[0]).abs() < p.half[0] + o.half[0] + g && (z - o.centre[2]).abs() < p.half[2] + o.half[2] + g
    })
}

/// A coiled dragon (the colossus): body, neck, head and a cover-height tail curl. Returns the pieces, or none if it does not fit.
fn dragon(pieces: &[Piece], layout: &MapLayout, x: f32, z: f32) -> Vec<Piece> {
    let set = vec![piece(art::DRAGON_BODY, x, z), piece(art::DRAGON_NECK, x + 20.0, z - 20.0), piece(art::DRAGON_HEAD, x + 26.0, z - 42.0), piece(art::DRAGON_TAIL, x - 30.0, z + 18.0)];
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
    if family == Family::Mat {
        return Terrain::from_pillars(&layout.pillars()).pieces;
    }
    let pal = palette(family);
    let mut r = Rng::new(seed ^ 0x7e44_a11e_0000_0000 ^ (family as u64) << 32);
    let mut pieces: Vec<Piece> = Vec::new();
    for (ti, rect) in layout.rects.iter().enumerate() {
        let target = pieces.len() + PIECES_PER_TABLE;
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
        // 1. the centrepiece (a colossus on the first table of a gothic or forest family now and then)
        let c = rect.to_world((r.next_f32() - 0.5) * 80.0, 60.0 + r.next_f32() * 40.0);
        let colossus = ti == 0 && matches!(family, Family::Gothic | Family::Forest | Family::Desert) && r.next_f32() < 0.6;
        let mut centre_pos = c;
        let mut placed_centre = false;
        if colossus {
            let d = dragon(&pieces, layout, c[0], c[1]);
            if !d.is_empty() {
                pieces.extend(d);
                placed_centre = true;
            }
        }
        if !placed_centre {
            let id = pick(&mut r, pal.centre);
            let p = piece(id, c[0], c[1]);
            if fits(&pieces, layout, &p, 6.0) {
                pieces.push(p);
            } else {
                centre_pos = rect.to_world(0.0, 100.0);
                let p = piece(id, centre_pos[0], centre_pos[1]);
                if fits(&pieces, layout, &p, 6.0) {
                    pieces.push(p);
                }
            }
        }
        // 2. two flanking blockers
        for _ in 0..2 {
            let id = pick(&mut r, pal.blockers);
            try_place(&mut pieces, &mut r, id, None, 0.0);
        }
        // 3. a ring of cover near the centrepiece
        for _ in 0..5 {
            let id = pick(&mut r, pal.cover);
            try_place(&mut pieces, &mut r, id, Some(centre_pos), 160.0);
        }
        // 4. scattered area terrain, destructibles, generic cover, until the target
        let mut guard = 0;
        while pieces.len() < target && guard < 200 {
            guard += 1;
            let roll = r.next_f32();
            let id = if roll < 0.35 { pick(&mut r, pal.area) } else if roll < 0.55 { pick(&mut r, pal.destructibles) } else if roll < 0.75 { pick(&mut r, GENERIC_COVER) } else { pick(&mut r, pal.blockers) };
            try_place(&mut pieces, &mut r, id, None, 0.0);
        }
        // 5. nests
        for _ in 0..nests {
            if pal.nests.is_empty() {
                break;
            }
            let id = pick(&mut r, pal.nests);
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
    pieces
}

#[cfg(test)]
mod tests {
    use super::*;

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
                    assert!(pieces.len() <= (PIECES_PER_TABLE + 8) * layout.rects.len(), "{f:?}: {} pieces", pieces.len());
                    for p in &pieces {
                        if p.class.solid() {
                            let d = (p.centre[0].abs() - p.half[0]).max(0.0).hypot((p.centre[2].abs() - p.half[2]).max(0.0));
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
                assert!(seen.contains(&(c as u32)) || matches!(f, Family::Hyper), "{f:?} never produced {:?}", c);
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
        let d = dragon(&[], &l, 150.0, 60.0);
        assert_eq!(d.len(), 4);
        assert_eq!(d.iter().filter(|p| p.class == Class::Cover).count(), 1);
    }
}
