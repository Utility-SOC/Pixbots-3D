//! Sculpting the kit and the part being worn (the owner, 2026-12-31: "the sculpting should be the kit, and part I'm already wearing. rather than
//! handcrafting from nothing"). The worn part's own drawn surface goes on the bench, and what is saved is only how far each of its points was moved,
//! tied to the slot, the kit and the part it was made on. The bot is drawn as always and the moved points are moved again, so a piece that is shot
//! off still goes. Drawing only: cells, hits, mass and the sim never see it.

use crate::chassis::Chassis;
use crate::mesh::{PartMesh, Vertex, HEX_FLAT};
use crate::model::{BodySlot, Build};
use crate::sculpt::{slot_serde, tri_normal, SculptPiece, SculptSet, SculptShape};
use serde::{Deserialize, Serialize};
use std::collections::HashMap;

type V3 = [f32; 3];

/// Steps a metre in which a point's place is kept, and its movement.
const PLACE: f32 = 64.0;
const MOVE: f32 = 256.0;
/// The furthest a point may be moved (metres).
pub const MAX_MOVE: f32 = 4.0;
/// Most moved points in one part.
pub const MAX_POINTS: usize = 40_000;
/// Edges longer than this are halved, so there are points to move in the middle of a plate.
const EDGE: f32 = 1.0;
/// On a part that changed since (raised, or a better kit of the same maker), a point follows the nearest moved one within this distance.
const NEAR: f32 = 0.6;

/// What was done to one part in one kit.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Reshape {
    #[serde(with = "slot_serde")]
    pub slot: BodySlot,
    pub kit: String,
    pub part: String,
    /// The part's hexes and the kit's tier at the time.
    pub shape: u32,
    /// Where each moved point was (from the part's first cube, 1/64 m) and how far it went (1/256 m).
    pub points: Vec<[i32; 6]>,
}

impl Reshape {
    pub fn validate(&self) -> Result<(), String> {
        let far = (MAX_MOVE * MOVE) as i32 + 1;
        let bad = |p: &[i32; 6]| p[..3].iter().any(|v| !(-8192..=8192).contains(v)) || p[3..].iter().any(|v| !(-far..=far).contains(v));
        if self.points.len() > MAX_POINTS || self.kit.len() > 64 || self.part.len() > 200 || self.points.iter().any(bad) {
            return Err("a sculpted part is out of bounds".into());
        }
        Ok(())
    }
}

/// Which part, in which kit, and where its first cube stands.
#[derive(Clone, Debug)]
pub struct Place {
    pub kit: String,
    pub part: String,
    pub shape: u32,
    anchor: V3,
}

impl Place {
    pub fn of(build: &Build, chassis: &Chassis, slot: BodySlot) -> Option<Place> {
        let i = build.parts.iter().position(|p| p.slot == slot)?;
        let part = &build.parts[i];
        let (placed, occupied) = crate::mesh::fold_layout(build, &chassis.style);
        let ymin = occupied.iter().map(|c| c[1]).min()?;
        let first = *part.hexes.first()?;
        let c = placed[i].iter().find(|(h, _)| *h == first)?.1;
        let mut hexes: Vec<[i32; 2]> = part.hexes.iter().map(|h| [h.q, h.r]).collect();
        hexes.sort_unstable();
        let kit = chassis.style.kits.slots[slot as usize - 1];
        let tier = if kit.is_some() { chassis.style.kits.tier as i32 } else { 0 };
        let shape = fnv(hexes.into_iter().flatten().chain([tier]).chain(part.blocks.iter().flatten().flatten().copied()));
        Some(Place {
            kit: kit.unwrap_or("bare").to_string(),
            part: part.identity(),
            shape,
            anchor: [c[0] as f32 * HEX_FLAT, (c[1] - ymin) as f32 * HEX_FLAT, c[2] as f32 * HEX_FLAT],
        })
    }

    /// A point's place as it is kept. (The odd offset keeps cube corners away from the line between two steps.)
    fn key(&self, p: V3) -> [i32; 3] {
        [0, 1, 2].map(|k| ((p[k] - self.anchor[k]) * PLACE + 0.137).round() as i32)
    }

    fn of_part(&self, slot: BodySlot, r: &Reshape) -> bool {
        r.slot == slot && r.kit == self.kit && r.part == self.part
    }
}

pub(crate) fn fnv(values: impl Iterator<Item = i32>) -> u32 {
    values.flat_map(|v| v.to_le_bytes()).fold(0x811c_9dc5, |h, b| (h ^ b as u32).wrapping_mul(0x0100_0193))
}

/// How far the points of one part were moved, to look up.
struct Moves<'a> {
    place: &'a Place,
    exact: HashMap<[i32; 3], V3>,
    /// The same points by their neighbourhood, for a part that changed since.
    near: HashMap<[i32; 3], Vec<(V3, V3)>>,
    lo: V3,
    hi: V3,
}

impl<'a> Moves<'a> {
    fn new(place: &'a Place, r: &Reshape) -> Moves<'a> {
        let mut m = Moves { place, exact: HashMap::new(), near: HashMap::new(), lo: [f32::MAX; 3], hi: [f32::MIN; 3] };
        for p in &r.points {
            let at = [0, 1, 2].map(|k| p[k] as f32 / PLACE + place.anchor[k]);
            let by = [3, 4, 5].map(|k| p[k] as f32 / MOVE);
            for k in 0..3 {
                m.lo[k] = m.lo[k].min(at[k] - NEAR);
                m.hi[k] = m.hi[k].max(at[k] + NEAR);
            }
            m.exact.insert([p[0], p[1], p[2]], by);
            if r.shape != place.shape {
                m.near.entry(at.map(|v| (v / NEAR).floor() as i32)).or_default().push((at, by));
            }
        }
        m
    }

    fn at(&self, p: V3) -> V3 {
        if let Some(by) = self.exact.get(&self.place.key(p)) {
            return *by;
        }
        if self.near.is_empty() {
            return [0.0; 3];
        }
        let c = p.map(|v| (v / NEAR).floor() as i32);
        let around = (-1..=1).flat_map(|x| (-1..=1).flat_map(move |y| (-1..=1).map(move |z| [c[0] + x, c[1] + y, c[2] + z])));
        let closest = around.filter_map(|c| self.near.get(&c)).flatten().map(|(at, by)| (dist2(*at, p), *by)).min_by(|a, b| a.0.total_cmp(&b.0));
        closest.map_or([0.0; 3], |(d, by)| by.map(|v| v * (1.0 - d.sqrt() / NEAR).max(0.0)))
    }

    /// Is this triangle anywhere near a moved point?
    fn reaches(&self, t: &[Vertex; 3]) -> bool {
        (0..3).all(|k| t.iter().any(|v| v.pos[k] >= self.lo[k]) && t.iter().any(|v| v.pos[k] <= self.hi[k]))
    }
}

fn dist2(a: V3, b: V3) -> f32 {
    (0..3).map(|k| (a[k] - b[k]) * (a[k] - b[k])).sum()
}

/// Halve every edge longer than `EDGE`, again and again. Whether an edge is halved depends on that edge alone, so neighbours stay joined.
fn split(t: [Vertex; 3], out: &mut Vec<Vertex>) {
    let mid = |a: &Vertex, b: &Vertex| Vertex {
        pos: [0, 1, 2].map(|k| (a.pos[k] + b.pos[k]) * 0.5),
        normal: a.normal,
        color: [0, 1, 2].map(|k| (a.color[k] + b.color[k]) * 0.5),
    };
    let long = |a: &Vertex, b: &Vertex| dist2(a.pos, b.pos) > EDGE * EDGE;
    let n = (0..3).filter(|&k| long(&t[k], &t[(k + 1) % 3])).count();
    if n == 0 {
        out.extend(t);
        return;
    }
    // turn it so that the cases below start at a known corner
    let first = (0..3).find(|&k| long(&t[k], &t[(k + 1) % 3]) && (n != 2 || long(&t[(k + 1) % 3], &t[(k + 2) % 3]))).unwrap_or(0);
    let [a, b, c] = [t[first], t[(first + 1) % 3], t[(first + 2) % 3]];
    let ab = mid(&a, &b);
    match n {
        1 => {
            split([a, ab, c], out);
            split([ab, b, c], out);
        }
        2 => {
            let bc = mid(&b, &c);
            split([ab, b, bc], out);
            split([a, ab, bc], out);
            split([a, bc, c], out);
        }
        _ => {
            let (bc, ca) = (mid(&b, &c), mid(&c, &a));
            split([a, ab, ca], out);
            split([ab, b, bc], out);
            split([ca, bc, c], out);
            split([ab, bc, ca], out);
        }
    }
}

/// The corners of one triangle, moved, with the normal they have now.
fn moved(t: &[Vertex], by: [V3; 3]) -> [Vertex; 3] {
    let pos = [0, 1, 2].map(|i| [0, 1, 2].map(|k| t[i].pos[k] + by[i][k]));
    let n = tri_normal(pos[0], pos[1], pos[2]);
    let same = by.iter().flatten().all(|v| *v == 0.0);
    [0, 1, 2].map(|i| Vertex { pos: pos[i], normal: if same { t[i].normal } else { n }, color: t[i].color })
}

impl SculptSet {
    /// Move the points the player moved, on the parts and kits they were moved on.
    pub fn reshape_parts(&self, parts: &mut [PartMesh], build: &Build, chassis: &Chassis) {
        for m in parts.iter_mut().filter(|m| self.worn.iter().any(|r| r.slot == m.slot)) {
            let Some(place) = Place::of(build, chassis, m.slot) else { continue };
            let Some(r) = self.worn.iter().find(|r| place.of_part(m.slot, r)) else { continue };
            let moves = Moves::new(&place, r);
            let mut out = Vec::with_capacity(m.verts.len() * 2);
            let mut small = Vec::new();
            for t in m.verts.as_chunks::<3>().0 {
                small.clear();
                if moves.reaches(t) {
                    split(*t, &mut small);
                }
                let by: Vec<V3> = small.iter().map(|v| moves.at(v.pos)).collect();
                if by.iter().flatten().all(|v| *v == 0.0) {
                    out.extend(t);
                    continue;
                }
                for (s, b) in small.as_chunks::<3>().0.iter().zip(by.as_chunks::<3>().0) {
                    out.extend(moved(s, *b));
                }
            }
            m.verts = out;
        }
    }
}

/// The worn part on the sculpting bench: its whole drawn surface, kit and all, as one piece the brushes work on.
#[derive(Clone, Debug)]
pub struct Worn {
    pub place: Place,
    /// The surface as it is now, in the bot's own metres.
    pub piece: SculptPiece,
    rest: Vec<V3>,
    /// The surface as it is drawn when nothing is moved, and where each of its triangles ends in `soup`, the same surface in small triangles.
    whole: Vec<Vertex>,
    ends: Vec<u32>,
    soup: Vec<Vertex>,
    corners: Vec<u32>,
}

impl Worn {
    /// `verts`: the part as it is drawn without any sculpting.
    pub fn new(slot: BodySlot, verts: &[Vertex], place: Place, set: &SculptSet) -> Worn {
        let mut soup = Vec::with_capacity(verts.len() * 2);
        let mut ends = Vec::with_capacity(verts.len() / 3);
        for t in verts.as_chunks::<3>().0 {
            split(*t, &mut soup);
            ends.push(soup.len() as u32);
        }
        let mut index: HashMap<[i32; 3], u32> = HashMap::new();
        let mut rest: Vec<V3> = Vec::new();
        let corners: Vec<u32> = soup
            .iter()
            .map(|v| {
                *index.entry(place.key(v.pos)).or_insert_with(|| {
                    rest.push(v.pos);
                    rest.len() as u32 - 1
                })
            })
            .collect();
        let mut piece = SculptPiece::new(slot, SculptShape::Box, [0.5; 3]);
        (piece.pos, piece.scale) = ([0.0; 3], [1.0; 3]);
        piece.tris = corners.as_chunks::<3>().0.to_vec();
        piece.verts.clone_from(&rest);
        if let Some(r) = set.worn.iter().find(|r| place.of_part(slot, r)) {
            let moves = Moves::new(&place, r);
            for v in &mut piece.verts {
                let by = moves.at(*v);
                *v = [0, 1, 2].map(|k| v[k] + by[k]);
            }
        }
        Worn { place, piece, rest, whole: verts.to_vec(), ends, soup, corners }
    }

    /// Its lowest and highest corner before any sculpting.
    pub fn bounds(&self) -> (V3, V3) {
        self.rest.iter().fold(([f32::MAX; 3], [f32::MIN; 3]), |(lo, hi), p| ([0, 1, 2].map(|k| lo[k].min(p[k])), [0, 1, 2].map(|k| hi[k].max(p[k]))))
    }

    /// Back to the plain part and kit.
    pub fn plain(&mut self) {
        self.piece.verts.clone_from(&self.rest);
    }

    /// No point goes further than `MAX_MOVE` from where it was.
    pub fn hold(&mut self) {
        for (v, r) in self.piece.verts.iter_mut().zip(&self.rest) {
            let d = dist2(*v, *r).sqrt();
            if d > MAX_MOVE {
                *v = [0, 1, 2].map(|k| r[k] + (v[k] - r[k]) * MAX_MOVE / d);
            }
        }
    }

    /// The surface to draw: in small triangles where it was moved, as it comes everywhere else.
    pub fn verts(&self) -> Vec<Vertex> {
        let by: Vec<V3> = self.piece.verts.iter().zip(&self.rest).map(|(v, r)| [0, 1, 2].map(|k| v[k] - r[k])).collect();
        let mut out = Vec::with_capacity(self.whole.len() * 2);
        let mut start = 0;
        for (t, &end) in self.whole.as_chunks::<3>().0.iter().zip(&self.ends) {
            let range = start..end as usize;
            start = end as usize;
            if self.corners[range.clone()].iter().all(|c| by[*c as usize] == [0.0; 3]) {
                out.extend(t);
                continue;
            }
            for (t, c) in self.soup[range.clone()].as_chunks::<3>().0.iter().zip(self.corners[range].as_chunks::<3>().0) {
                out.extend(moved(t, c.map(|c| by[c as usize])));
            }
        }
        out
    }

    /// What was changed, to be saved. None for a plain part; an error if more points were moved than are kept.
    pub fn changes(&self) -> Result<Option<Reshape>, String> {
        let mut points: Vec<[i32; 6]> = Vec::new();
        for (v, r) in self.piece.verts.iter().zip(&self.rest) {
            let (at, by) = (self.place.key(*r), [0, 1, 2].map(|k| ((v[k] - r[k]) * MOVE).round() as i32));
            if by != [0; 3] {
                points.push([at[0], at[1], at[2], by[0], by[1], by[2]]);
            }
        }
        if points.len() > MAX_POINTS {
            return Err(format!("{} points moved, {MAX_POINTS} can be kept: smooth or undo some", points.len()));
        }
        points.sort_unstable();
        let (kit, part, shape) = (self.place.kit.clone(), self.place.part.clone(), self.place.shape);
        Ok((!points.is_empty()).then_some(Reshape { slot: self.piece.slot, kit, part, shape, points }))
    }

    /// The changes put into `list` in place of the ones this part had in this kit.
    pub fn keep_in(&self, list: &mut Vec<Reshape>) -> Result<(), String> {
        let new = self.changes()?;
        list.retain(|r| !self.place.of_part(self.piece.slot, r));
        list.extend(new);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::KitSet;
    use crate::mesh::{build_meshes, build_meshes_masked, MeshMode};
    use crate::sculpt::SculptBrush;

    fn bot(kit: &str) -> (Build, Chassis) {
        let b = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        (b, Chassis::standard().with_kits(KitSet::parse(kit)))
    }

    fn part(b: &Build, c: &Chassis, slot: BodySlot) -> Vec<Vertex> {
        build_meshes(b, c, MeshMode::Fold).into_iter().find(|m| m.slot == slot).unwrap().verts
    }

    fn bench(b: &Build, c: &Chassis, slot: BodySlot, set: &SculptSet) -> Worn {
        Worn::new(slot, &part(b, c, slot), Place::of(b, c, slot).unwrap(), set)
    }

    /// Pull the front of the part out, as a brush does.
    fn pull(w: &mut Worn) {
        let (lo, hi) = w.bounds();
        // (a part may have a gap in its middle: the nearest place to it that is solid)
        let from = |k: i32| [(lo[0] + hi[0]) * 0.5 + 0.1 + (k % 9 - 4) as f32, (lo[1] + hi[1]) * 0.5 + 0.1 + (k / 9 - 4) as f32, lo[2] - 30.0];
        let mut tries: Vec<i32> = (0..81).collect();
        tries.sort_by_key(|k| (k % 9 - 4).abs() + (k / 9 - 4).abs());
        let (_, hit, n) = tries.into_iter().find_map(|k| w.piece.raycast(from(k), [0.0, 0.0, 1.0])).expect("the part is there");
        w.piece.apply_brush(SculptBrush::Pull, hit, n, 1.8, 0.8, false, [0.0; 3]);
        w.hold();
    }

    fn drawn(set: &SculptSet, b: &Build, c: &Chassis, mut m: Vec<PartMesh>) -> Vec<PartMesh> {
        set.reshape_parts(&mut m, b, c);
        m
    }

    #[test]
    fn a_brush_works_on_the_worn_kit_itself_and_the_bot_wears_what_was_made() {
        for kit in ["prime", "shadow", ""] {
            let (b, c) = bot(kit);
            for p in &b.parts {
                let mut w = bench(&b, &c, p.slot, &SculptSet::default());
                assert_eq!(w.changes(), Ok(None), "{kit} {:?}: plain to begin with", p.slot);
                pull(&mut w);
                let mut set = SculptSet::default();
                w.keep_in(&mut set.worn).unwrap();
                assert!(!set.worn[0].points.is_empty(), "{kit} {:?}", p.slot);
                let set = SculptSet::parse(&serde_json::to_string(&set).unwrap()).expect("saved and read back");
                let plain = build_meshes(&b, &c, MeshMode::Fold);
                for (m, was) in drawn(&set, &b, &c, plain.clone()).iter().zip(&plain) {
                    if m.slot != p.slot {
                        assert_eq!(m.verts, was.verts, "the other parts are as they were");
                        continue;
                    }
                    let furthest = |v: &[Vertex]| v.iter().map(|v| v.pos[2]).fold(f32::MAX, f32::min);
                    assert_ne!(m.verts, was.verts);
                    assert!((furthest(&m.verts) - furthest(&w.verts())).abs() < 0.01, "{kit} {:?}: as on the bench", p.slot);
                }
                // open again: as it was left, and plain again on request
                let mut again = bench(&b, &c, p.slot, &set);
                assert_eq!(again.changes().unwrap().as_ref(), Some(&set.worn[0]));
                again.plain();
                let mut list = set.worn.clone();
                again.keep_in(&mut list).unwrap();
                assert!(list.is_empty());
            }
        }
    }

    #[test]
    fn a_cube_shot_off_still_goes_and_the_rest_keeps_its_shape() {
        let (b, c) = bot("prime");
        let mut w = bench(&b, &c, BodySlot::Torso, &SculptSet::default());
        pull(&mut w);
        let mut set = SculptSet::default();
        w.keep_in(&mut set.worn).unwrap();
        let (placed, occupied) = crate::mesh::fold_layout(&b, &c.style);
        let ymin = occupied.iter().map(|c| c[1]).min().unwrap();
        let i = b.parts.iter().position(|p| p.slot == BodySlot::Torso).unwrap();
        let all: std::collections::HashSet<[i32; 3]> = placed[i].iter().map(|(_, c)| [c[0], c[1] - ymin, c[2]]).collect();
        let torso = |m: Vec<PartMesh>| m.into_iter().find(|m| m.slot == BodySlot::Torso).unwrap().verts;
        let one = [*all.iter().min().unwrap()].into_iter().collect();
        let (plain, hurt) = (torso(build_meshes_masked(&b, &c, &one)), torso(drawn(&set, &b, &c, build_meshes_masked(&b, &c, &one))));
        assert_ne!(plain, hurt, "what is left of it is still sculpted");
        let (plain, gone) = (torso(build_meshes_masked(&b, &c, &all)), torso(drawn(&set, &b, &c, build_meshes_masked(&b, &c, &all))));
        assert!(gone.len() < hurt.len() && plain.len() <= gone.len(), "no piece comes back: {} {}", plain.len(), gone.len());
    }

    #[test]
    fn each_part_and_kit_has_its_own_and_a_raised_part_keeps_it() {
        let (mut b, c) = bot("prime");
        let mut w = bench(&b, &c, BodySlot::Torso, &SculptSet::default());
        pull(&mut w);
        let mut set = SculptSet::default();
        w.keep_in(&mut set.worn).unwrap();
        let (_, other) = bot("shadow");
        assert_eq!(bench(&b, &other, BodySlot::Torso, &set).changes(), Ok(None), "another kit is plain");
        let mut w = bench(&b, &other, BodySlot::Torso, &set);
        pull(&mut w);
        w.keep_in(&mut set.worn).unwrap();
        assert_eq!(set.worn.len(), 2, "nothing is thrown away");
        let t = b.parts.iter_mut().find(|p| p.slot == BodySlot::Torso).unwrap();
        for _ in 0..t.raise().unwrap() {
            let h = *t.edge().last().unwrap();
            assert!(t.lay_hex(h));
        }
        assert!(bench(&b, &c, BodySlot::Torso, &set).changes().unwrap().is_some(), "raised, it is still sculpted");
    }

    #[test]
    fn old_files_load_and_bad_ones_are_refused() {
        assert!(SculptSet::parse(r#"{"pieces":[]}"#).unwrap().worn.is_empty());
        let bad = |p: &str| format!(r#"{{"pieces":[],"worn":[{{"slot":1,"kit":"prime","part":"x","shape":1,"points":[{p}]}}]}}"#);
        assert!(SculptSet::parse(&bad("[1,2,3,4,5,6]")).is_ok());
        assert!(SculptSet::parse(&bad("[1,2,3,4,5,9999]")).is_err());
        assert!(SculptSet::parse(&bad("[99999,2,3,4,5,6]")).is_err());
    }

    #[test]
    fn halved_triangles_are_small_and_cover_the_same_area() {
        let v = |x: f32, y: f32| Vertex { pos: [x, y, 0.0], normal: [0.0, 0.0, 1.0], color: [0.5; 3] };
        for t in [[v(0.0, 0.0), v(6.0, 0.0), v(0.0, 3.0)], [v(0.0, 0.0), v(5.0, 0.0), v(5.0, 0.3)], [v(0.0, 0.0), v(0.5, 0.0), v(0.0, 0.5)]] {
            let mut out = Vec::new();
            split(t, &mut out);
            let area = |t: &[Vertex]| {
                let d = |i: usize, k: usize| t[i].pos[k] - t[0].pos[k];
                (d(1, 0) * d(2, 1) - d(1, 1) * d(2, 0)) * 0.5
            };
            let sum: f32 = out.as_chunks::<3>().0.iter().map(|t| area(t)).sum();
            assert!((sum - area(&t)).abs() < 1e-3);
            assert!(out.as_chunks::<3>().0.iter().all(|t| area(t) > 0.0 && (0..3).all(|k| dist2(t[k].pos, t[(k + 1) % 3].pos) <= EDGE * EDGE)));
        }
    }
}
