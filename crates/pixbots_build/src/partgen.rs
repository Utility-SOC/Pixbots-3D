//! Generated components: a part's hex pattern, informed by the maker that built it (`docs/CORPS.md`).
//!
//! A drop only says which slot, what rarity, and carries a seed; the field of hexes is made here when it is fitted. Every part keeps its slot's plumbing exactly
//! (the link hexes, the Energy Intake or Torso Return, on the same coordinates as the stock part, so the energy can still get in and out) joined by a skeleton
//! of hexes, then grows outward one neighbour at a time. What the maker is decides which neighbour is next:
//!
//! | maker | pattern |
//! |---|---|
//! | Farsight | a long needle, a barrel of hexes in a line |
//! | Aegis | a dense, compact disc: a plated block |
//! | Shadow | a ring with a hollow middle, a ziggurat of stepped hexes |
//! | Velocity | a lean ellipse, long and sleek |
//! | Keeneye | a rosette: spokes from the centre like a radar dish |
//! | Prime | a plain rectangular brick |
//! | Gridwork | a honeycomb lattice with deliberate holes |
//! | Heartwood | ragged and branching, a tree |
//!
//! A part gets two hexes more per rarity step. Everything is a pure function of (slot, rarity, maker, seed): the same drop is always the same part.

use crate::model::{BodySlot, Part};
use crate::stock::MAKERS;
use pixbots_core::hex::HexCoord;
use pixbots_dmath::Det as _;
use std::collections::HashSet;

/// Display names, in bay order (`stock::NAMES`).
pub const MAKER_NAMES: [&str; MAKERS] = ["Farsight", "Aegis", "Shadow", "Velocity", "Keeneye", "Prime", "Gridwork", "Heartwood"];

/// Hexes a part gains per rarity step, and the most any part may have.
pub const HEXES_PER_RARITY: usize = 2;
/// A Mythic backpack is a much bigger pack: this many hexes on top of the usual rarity growth.
pub const MYTHIC_BACKPACK_BONUS: usize = 8;
pub const MAX_HEXES: usize = 40;

/// The stock builds' parts are the templates: the same slot always plumbs the same way.
const TEMPLATE: &str = include_str!("../../../config/builds/starter.json");

/// Was this part made by `generate` (its name is a maker's name and a slot)? The body follows a generated part's layout row by row; an authored stock part
/// keeps its box-filled look.
pub fn is_generated(p: &Part) -> bool {
    MAKER_NAMES.iter().any(|m| p.name.strip_prefix(m).is_some_and(|rest| rest.starts_with(' ')))
}

/// A loot drop's slot number (0 torso, 1 left arm, 2 right arm, 3 left leg, 4 right leg, 5 head, 7 backpack) as a body slot.
pub fn slot_of_drop(slot: u8) -> Option<BodySlot> {
    Some(match slot {
        0 => BodySlot::Torso,
        1 => BodySlot::LeftArm,
        2 => BodySlot::RightArm,
        3 => BodySlot::LeftLeg,
        4 => BodySlot::RightLeg,
        5 => BodySlot::Head,
        7 => BodySlot::Backpack,
        _ => return None,
    })
}

/// The stock part of a slot (the starter's): the plumbing every part of that slot keeps.
pub fn stock(slot: BodySlot) -> Option<Part> {
    template(slot)
}

fn template(slot: BodySlot) -> Option<Part> {
    crate::load::parse_build(TEMPLATE).ok()?.parts.into_iter().find(|p| p.slot == slot)
}

fn xy(h: HexCoord) -> (f32, f32) {
    (h.q as f32 + h.r as f32 * 0.5, h.r as f32 * 0.866_025_4)
}

/// A small deterministic number in 0..1 for (seed, hex).
fn jitter(seed: u32, h: HexCoord) -> f32 {
    let mut x = (seed as u64) ^ ((h.q as u64 & 0xffff) << 16) ^ ((h.r as u64 & 0xffff) << 32) ^ 0x9E37_79B9_7F4A_7C15;
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x ^ (x >> 31)) >> 40) as f32 / (1u64 << 24) as f32
}

/// The hexes on the straight line between two (cube-coordinate lerp), both included.
fn line(a: HexCoord, b: HexCoord) -> Vec<HexCoord> {
    let n = ((a.q - b.q).abs()).max((a.r - b.r).abs()).max(((a.q + a.r) - (b.q + b.r)).abs()).max(1);
    (0..=n)
        .map(|i| {
            let t = i as f32 / n as f32;
            let (fq, fr) = (a.q as f32 + (b.q - a.q) as f32 * t, a.r as f32 + (b.r - a.r) as f32 * t);
            let fs = -fq - fr;
            let (mut rq, mut rr, rs) = (fq.round(), fr.round(), fs.round());
            let (dq, dr, ds) = ((rq - fq).abs(), (rr - fr).abs(), (rs - fs).abs());
            if dq > dr && dq > ds {
                rq = -rr - rs;
            } else if dr > ds {
                rr = -rq - rs;
            }
            HexCoord::new(rq as i32, rr as i32)
        })
        .collect()
}

/// What the growth knows about the shape so far.
struct Ctx {
    centre: (f32, f32),
    /// Unit vector along the part's long axis (between its furthest-apart sinks).
    axis: (f32, f32),
    seed: u32,
    /// The radius a disc of the final size would have (a ring is drawn at it).
    radius: f32,
}

/// How much the maker dislikes growing into `h` (lower is better). `nn` is how many of `h`'s neighbours the shape already holds.
/// (The user, 2026-12-04, on the previewed shapes: the five makers below were janky once the hex grid became cube faces: needles one hex wide,
/// rings that were not rings, blobs for a tree. Aegis, Velocity and Prime stay as they were.)
fn cost(maker: usize, h: HexCoord, c: &Ctx, nn: usize) -> f32 {
    let (x, y) = xy(h);
    let (dx, dy) = (x - c.centre.0, y - c.centre.1);
    let dist = (dx * dx + dy * dy).sqrt();
    let along = dx * c.axis.0 + dy * c.axis.1;
    let perp = -dx * c.axis.1 + dy * c.axis.0;
    let noise = jitter(c.seed, h);
    match maker {
        0 => (along / 6.5).powi(2) + (perp / 1.7).powi(2) + noise * 0.05, // farsight: a slim barrel, three rows thick, never a one-hex plank
        1 => dist + noise * 0.1,                                          // aegis: a compact disc
        2 => (dist - c.radius * 0.95).abs() * 1.2 + if nn < 2 { 0.6 } else { 0.0 } + noise * 0.05, // shadow: a real ring with a thick wall
        3 => (along / 3.0).powi(2) + (perp / 1.0).powi(2) + noise * 0.05, // velocity: a lean ellipse
        4 => {
            // keeneye: short fat spokes along the three axes through the centre, the rosette kept tight
            let spoke = |ang: f32| (-dx * ang.dsin() + dy * ang.dcos()).abs();
            spoke(0.0).min(spoke(std::f32::consts::FRAC_PI_3)).min(spoke(2.0 * std::f32::consts::FRAC_PI_3)) * 0.9 + dist * 0.55 + noise * 0.05
        }
        5 => dx.abs().max(dy.abs() * 1.15) + noise * 0.05, // prime: a brick
        6 => {
            // gridwork: a honeycomb, every third hex of the triangular lattice a hole
            let hole = (h.q + 2 * h.r).rem_euclid(3) == 0;
            dist * 0.5 + if hole { 6.0 } else { 0.0 } + noise * 0.05
        }
        // heartwood: branches, no fat clumps, a short reach
        _ => noise * 1.1 + dist * 0.35 + if nn >= 3 { 1.2 } else { 0.0 } - if nn == 1 { 0.3 } else { 0.0 },
    }
}

/// Grow `set` (a connected field) to `n` hexes the way `maker` builds: one neighbour at a time. `sinks` give the long axis.
fn grow(mut set: Vec<HexCoord>, sinks: &[HexCoord], n: usize, maker: usize, seed: u32) -> Vec<HexCoord> {
    // the long axis: between the two sinks furthest apart (a part with one sink points along its own spread)
    let (mut best, mut axis) = (0.0f32, (1.0f32, 0.0f32));
    for a in sinks {
        for b in sinks {
            let (ax, ay) = xy(*a);
            let (bx, by) = xy(*b);
            let d = ((bx - ax).powi(2) + (by - ay).powi(2)).sqrt();
            if d > best {
                best = d;
                axis = ((bx - ax) / d, (by - ay) / d);
            }
        }
    }
    let mut taken: HashSet<HexCoord> = set.iter().copied().collect();
    while set.len() < n {
        let (mut sx, mut sy) = (0.0, 0.0);
        for h in &set {
            let (x, y) = xy(*h);
            sx += x;
            sy += y;
        }
        let ctx =
            Ctx { centre: (sx / set.len() as f32, sy / set.len() as f32), axis, seed, radius: ((n as f32 / std::f32::consts::PI).sqrt() * 0.95).max(1.9) };
        let mut pick: Option<(f32, HexCoord)> = None;
        for h in &set {
            for d in 0..6 {
                let c = h.neighbor(d);
                if taken.contains(&c) {
                    continue;
                }
                let nn = (0..6).filter(|d| taken.contains(&c.neighbor(*d))).count();
                let k = cost(maker, c, &ctx, nn);
                if pick.map_or(true, |(b, bh)| k < b || (k == b && (c.q, c.r) < (bh.q, bh.r))) {
                    pick = Some((k, c));
                }
            }
        }
        let Some((_, h)) = pick else { break };
        taken.insert(h);
        set.push(h);
    }
    set
}

/// `part` with its field grown by `extra` hexes in `maker`'s pattern. Every tile and sink stays exactly where it is (the new hexes only add room).
pub fn enlarge(part: &Part, extra: usize, maker: usize, seed: u32) -> Part {
    let mut p = part.clone();
    let n = (p.hexes.len() + extra).min(MAX_HEXES.max(p.hexes.len()));
    p.hexes = grow(p.hexes.clone(), &p.fixed_sinks, n, maker % MAKERS, seed);
    p.hexes.sort_by_key(|h| (h.r, h.q));
    p
}

#[cfg(test)]
/// Which of the field's hexes are on its edge (fewer than six neighbours in the field).
fn is_edge(field: &HashSet<HexCoord>, h: HexCoord) -> bool {
    (0..6).any(|d| !field.contains(&h.neighbor(d)))
}

#[cfg(test)]
/// Can energy walk from `from` to `to` through the field, never stepping on one of the `blocked` hexes (the other links)?
fn reachable(field: &HashSet<HexCoord>, from: HexCoord, to: HexCoord, blocked: &HashSet<HexCoord>) -> bool {
    let mut seen: HashSet<HexCoord> = HashSet::new();
    let mut todo = vec![from];
    while let Some(h) = todo.pop() {
        if h == to {
            return true;
        }
        if !seen.insert(h) {
            continue;
        }
        todo.extend((0..6).map(|d| h.neighbor(d)).filter(|n| field.contains(n) && (*n == to || !blocked.contains(n))));
    }
    false
}

/// The hex `k` steps out from the centre along direction `d`.
fn ray_hex(d: usize, k: i32) -> HexCoord {
    let mut h = HexCoord::new(0, 0);
    for _ in 0..k {
        h = h.neighbor(d);
    }
    h
}

/// Which of the six lines out from the centre a hex sits on (0 if it sits on none).
fn dir_of(c: HexCoord) -> usize {
    let dist = c.q.abs().max(c.r.abs()).max((c.q + c.r).abs());
    (0..6).find(|d| ray_hex(*d, dist) == c).unwrap_or(0)
}

/// A main chassis: each link sits at the remote end of its own straight line out from the reactor (the line it is on in the stock chassis), so the reactor's
/// energy reaches every link along a clear path with room on it for amplifiers, and a roomier shape gives a longer line. Returns the field and the link
/// hexes in the template's link order.
fn chassis(base: &Part, n: usize, maker: usize, seed: u32) -> (Vec<HexCoord>, Vec<HexCoord>) {
    let core = HexCoord::new(0, 0);
    let dirs: Vec<usize> = base.tiles.iter().filter(|t| crate::flow::is_link(&t.tile_type)).map(|t| dir_of(t.coord)).collect();
    // the skeleton: the reactor and each line out to the stock distance
    let mut skeleton = vec![core];
    for d in &dirs {
        for k in 1..=2 {
            let h = ray_hex(*d, k);
            if !skeleton.contains(&h) {
                skeleton.push(h);
            }
        }
    }
    let field = grow(skeleton.clone(), &base.fixed_sinks, n.max(skeleton.len()), maker, seed);
    let set: HashSet<HexCoord> = field.iter().copied().collect();
    let at = dirs
        .iter()
        .map(|d| {
            let mut k = 2;
            while set.contains(&ray_hex(*d, k + 1)) {
                k += 1;
            }
            ray_hex(*d, k)
        })
        .collect();
    (field, at)
}

/// A part for `slot` made by `maker` (an index into `MAKER_NAMES`) at `rarity` from `seed`. `None` for a slot without a template.
/// A part a rarity up from the same maker and seed always takes in the one below it, hex for hex, and adds to it (the user, 2026-11-29:
/// "every single rarer part should be bigger than the rarity below it", per maker): each rarity's own layout, joined with the last's.
pub fn generate(slot: BodySlot, rarity: u8, maker: usize, seed: u32) -> Option<Part> {
    use std::collections::HashMap;
    use std::sync::Mutex;
    static MEMO: Mutex<Option<HashMap<(u8, u8, usize, u32), Option<Part>>>> = Mutex::new(None);
    let key = (slot as u8, rarity.min(4), maker % MAKERS, seed);
    if let Some(hit) = MEMO.lock().ok().and_then(|m| m.as_ref().and_then(|m| m.get(&key).cloned())) {
        return hit;
    }
    let made = grown(slot, rarity.min(4), maker % MAKERS, seed);
    if let Ok(mut m) = MEMO.lock() {
        m.get_or_insert_with(HashMap::new).insert(key, made.clone());
    }
    made
}

/// One part's volume in cubes on the standard chassis (a limb hung on the stock torso): the measure the displacement budget and the
/// growth rule share.
pub fn volume_of(p: &Part) -> usize {
    // a limb is measured on the stock torso: laid out alone, with nothing to hang from, it took over a hundred times as long
    let mut parts = Vec::new();
    if p.slot != BodySlot::Torso {
        if let Some(t) = template(BodySlot::Torso) {
            parts.push(t);
        }
    }
    parts.push(p.clone());
    crate::part_volumes(&crate::model::Build { name: "v".into(), parts }, &crate::Chassis::standard())
        .into_iter()
        .find(|(s, _)| *s == p.slot)
        .map_or(0, |(_, n)| n)
}

fn grown(slot: BodySlot, rarity: u8, maker: usize, seed: u32) -> Option<Part> {
    let mut p = generate_one(slot, rarity, maker, seed)?;
    if rarity == 0 {
        return Some(p);
    }
    let Some(below) = generate(slot, rarity - 1, maker, seed) else { return Some(p) };
    // a torso's links stay on the far end of their lines (the limbs hang there): nothing is kept or added beyond one
    let beyond: Vec<HexCoord> = if slot == BodySlot::Torso {
        p.tiles
            .iter()
            .filter(|t| crate::flow::is_link(&t.tile_type))
            .flat_map(|t| {
                let (d, k0) = (dir_of(t.coord), t.coord.q.abs().max(t.coord.r.abs()).max((t.coord.q + t.coord.r).abs()));
                (1..=12).map(move |k| ray_hex(d, k0 + k))
            })
            .collect()
    } else {
        Vec::new()
    };
    for h in &below.hexes {
        if !p.hexes.contains(h) && !beyond.contains(h) {
            p.hexes.push(*h);
        }
    }
    // the cubes do not always follow the hexes (the chest fill follows the shape), so add a hex at a time, at the top first, until it is
    // bigger than the rarity below
    let need = volume_of(&below);
    for _ in 0..40 {
        if volume_of(&p) > need {
            break;
        }
        let mut free: Vec<HexCoord> =
            p.hexes.iter().flat_map(|h| (0..6).map(move |d| h.neighbor(d))).filter(|n| !p.hexes.contains(n) && !beyond.contains(n)).collect();
        free.sort_by_key(|h| (h.r, h.q.abs(), h.q));
        free.dedup();
        let Some(h) = free.first().copied() else { break };
        p.hexes.push(h);
    }
    Some(p)
}

/// One rarity's part on its own (its field may not hold the rarity below's: `generate` joins them).
fn generate_one(slot: BodySlot, rarity: u8, maker: usize, seed: u32) -> Option<Part> {
    let base = template(slot)?;
    let maker = maker % MAKERS;
    let rarity = rarity.min(4);
    let bonus = if slot == BodySlot::Backpack && rarity >= 4 { MYTHIC_BACKPACK_BONUS } else { 0 };
    let want = base.hexes.len() + rarity as usize * HEXES_PER_RARITY + bonus;
    let plumbing = |t: &&crate::model::Tile| t.is_fixed || crate::flow::is_link(&t.tile_type) || t.tile_type == "Energy Intake";
    if slot == BodySlot::Torso {
        // links on the remote edges of this chassis' own shape (a roomier chassis leaves room between the reactor and a limb for amplifiers)
        let (mut field, at) = chassis(&base, want.clamp(7, MAX_HEXES), maker, seed);
        field.sort_by_key(|h| (h.r, h.q));
        let mut tiles: Vec<crate::model::Tile> = Vec::new();
        let mut sinks = vec![HexCoord::new(0, 0)];
        for (t, h) in base.tiles.iter().filter(|t| crate::flow::is_link(&t.tile_type)).zip(&at) {
            let mut t = t.clone();
            t.coord = *h;
            tiles.push(t);
            sinks.push(*h);
        }
        // a main chassis comes with its own Core Reactor at the chassis' rarity, on the centre hex (as many faces as that rarity allows, east and west first)
        let mut core = crate::model::Tile::fresh("Core Reactor", rarity);
        core.coord = HexCoord::new(0, 0);
        // the faces point down the arms' lines first (right arm, then left), then the rest
        let mut order: Vec<u8> = Vec::new();
        for want in ["Right Arm Link", "Left Arm Link"] {
            if let Some(i) = base.tiles.iter().filter(|t| crate::flow::is_link(&t.tile_type)).position(|t| t.tile_type == want) {
                order.push(dir_of(base.tiles.iter().filter(|t| crate::flow::is_link(&t.tile_type)).nth(i).map(|t| t.coord).unwrap_or(core_hex())) as u8);
            }
        }
        for d in 0..6u8 {
            if !order.contains(&d) {
                order.push(d);
            }
        }
        core.faces = order.into_iter().take(crate::flow::max_faces("Core Reactor", core.rarity).max(1)).collect();
        tiles.push(core);
        return Some(Part { slot, rarity, name: format!("{} {}", MAKER_NAMES[maker], slot_word(slot)), hexes: field, fixed_sinks: sinks, tiles, blocks: None });
    }
    let sinks = base.fixed_sinks.clone();
    // the plumbing hexes and a skeleton that joins them
    let mut set: Vec<HexCoord> = Vec::new();
    let push = |set: &mut Vec<HexCoord>, h: HexCoord| {
        if !set.contains(&h) {
            set.push(h);
        }
    };
    for s in &sinks {
        push(&mut set, *s);
    }
    for t in base.tiles.iter().filter(plumbing) {
        push(&mut set, t.coord);
    }
    for w in sinks.windows(2) {
        for h in line(w[0], w[1]) {
            push(&mut set, h);
        }
    }
    // an arm's energy runs in a straight line out from its intake (east for the right arm, west for the left): that ray is part of the field, with room on it for
    // amplifiers, and its far end is where the arm's weapon mount goes
    let arm_sign = match slot {
        BodySlot::RightArm => Some(1),
        BodySlot::LeftArm => Some(-1),
        _ => None,
    };
    let ray_len = 4 + rarity as i32 / 2;
    if let Some(sign) = arm_sign {
        for i in 0..=ray_len {
            push(&mut set, HexCoord::new(sign * i, 0));
        }
    }
    let skeleton = set.clone();
    let n = want.clamp(skeleton.len(), MAX_HEXES.max(skeleton.len()));
    let mut set = grow(set, &sinks, n, maker, seed);
    set.sort_by_key(|h| (h.r, h.q));
    let mut tiles: Vec<crate::model::Tile> = base.tiles.into_iter().filter(|t| plumbing(&t)).collect();
    if let Some(sign) = arm_sign {
        // the intake sends its energy out along the ray, and every arm comes with a weapon mount of its own rarity at the far end of it
        for t in tiles.iter_mut().filter(|t| t.tile_type == "Energy Intake") {
            t.faces = vec![if sign > 0 { 0 } else { 3 }];
        }
        let mut m = crate::model::Tile::fresh("Weapon Mount", rarity);
        m.coord = HexCoord::new(sign * ray_len, 0);
        tiles.push(m);
    }
    Some(Part { slot, rarity, name: format!("{} {}", MAKER_NAMES[maker], slot_word(slot)), hexes: set, fixed_sinks: sinks, tiles, blocks: None })
}

fn core_hex() -> HexCoord {
    HexCoord::new(0, 0)
}

fn slot_word(s: BodySlot) -> &'static str {
    match s {
        BodySlot::Torso => "torso",
        BodySlot::LeftArm => "left arm",
        BodySlot::RightArm => "right arm",
        BodySlot::LeftLeg => "left leg",
        BodySlot::RightLeg => "right leg",
        BodySlot::Head => "head",
        BodySlot::Backpack => "backpack",
        BodySlot::Drone => "drone",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SLOTS: [BodySlot; 6] = [BodySlot::Torso, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Head];

    fn connected(hexes: &[HexCoord]) -> bool {
        let all: HashSet<HexCoord> = hexes.iter().copied().collect();
        let mut seen: HashSet<HexCoord> = HashSet::new();
        let mut todo = vec![hexes[0]];
        while let Some(h) = todo.pop() {
            if seen.insert(h) {
                todo.extend((0..6).map(|d| h.neighbor(d)).filter(|n| all.contains(n)));
            }
        }
        seen.len() == all.len()
    }

    fn mean_dist(p: &Part) -> f32 {
        let pts: Vec<(f32, f32)> = p.hexes.iter().map(|h| xy(*h)).collect();
        let (cx, cy) = (pts.iter().map(|p| p.0).sum::<f32>() / pts.len() as f32, pts.iter().map(|p| p.1).sum::<f32>() / pts.len() as f32);
        pts.iter().map(|p| ((p.0 - cx).powi(2) + (p.1 - cy).powi(2)).sqrt()).sum::<f32>() / pts.len() as f32
    }

    #[test]
    fn every_maker_makes_every_slot_with_the_plumbing_intact_connected_and_two_hexes_bigger_per_rarity() {
        for slot in SLOTS {
            let stock = template(slot).unwrap();
            for maker in 0..MAKERS {
                let mut last = 0;
                for rarity in 0..5u8 {
                    let p = generate(slot, rarity, maker, 12345).unwrap();
                    assert!(connected(&p.hexes), "{slot:?} {maker} r{rarity} is one piece");
                    assert!(p.fixed_sinks.iter().all(|s| p.hexes.contains(s)), "sinks are on the field");
                    if slot == BodySlot::Torso {
                        // the chassis sets its own link hexes on its own shape: the same links, each on the field, each with a legal way from the reactor
                        let field: HashSet<HexCoord> = p.hexes.iter().copied().collect();
                        let links: Vec<&crate::model::Tile> = p.tiles.iter().filter(|t| crate::flow::is_link(&t.tile_type)).collect();
                        let blocked: HashSet<HexCoord> = links.iter().map(|t| t.coord).collect();
                        assert_eq!(links.len(), 6);
                        assert!(
                            links.iter().all(|t| field.contains(&t.coord) && reachable(&field, HexCoord::new(0, 0), t.coord, &blocked)),
                            "{maker} r{rarity}: every link has a legal path"
                        );
                        let distinct: HashSet<HexCoord> = blocked.clone();
                        assert_eq!(distinct.len(), 6, "a hex each");
                        assert!(links.iter().all(|t| is_edge(&field, t.coord)), "{maker} r{rarity}: every link is on the remote edge of its line");
                        assert!(
                            links.iter().all(|t| ray_hex(dir_of(t.coord), t.coord.q.abs().max(t.coord.r.abs()).max((t.coord.q + t.coord.r).abs())) == t.coord),
                            "each link is on a straight line out from the reactor"
                        );
                        assert!(p.hexes.len() <= MAX_HEXES + 12, "no runaway fields: {}", p.hexes.len());
                        let mut want: Vec<&str> = stock.tiles.iter().filter(|t| crate::flow::is_link(&t.tile_type)).map(|t| t.tile_type.as_str()).collect();
                        let mut got: Vec<&str> = links.iter().map(|t| t.tile_type.as_str()).collect();
                        want.sort();
                        got.sort();
                        assert_eq!(got, want);
                    } else {
                        assert_eq!(p.fixed_sinks, stock.fixed_sinks, "same plumbing hexes as the stock part");
                    }
                    let plumbing = |x: &Part| {
                        x.tiles
                            .iter()
                            .filter(|t| t.is_fixed || crate::flow::is_link(&t.tile_type) || t.tile_type == "Energy Intake")
                            .map(|t| (t.tile_type.clone(), t.coord))
                            .collect::<Vec<_>>()
                    };
                    if slot != BodySlot::Torso {
                        assert_eq!(plumbing(&p), plumbing(&stock), "the links and intakes are where they were");
                    }
                    let loose: Vec<&str> = p
                        .tiles
                        .iter()
                        .filter(|t| !(t.is_fixed || crate::flow::is_link(&t.tile_type) || t.tile_type == "Energy Intake"))
                        .map(|t| t.tile_type.as_str())
                        .collect();
                    let arm = matches!(slot, BodySlot::LeftArm | BodySlot::RightArm);
                    assert_eq!(
                        loose,
                        if slot == BodySlot::Torso {
                            vec!["Core Reactor"]
                        } else if arm {
                            vec!["Weapon Mount"]
                        } else {
                            vec![]
                        },
                        "a chassis brings a reactor, an arm a mount, nothing else loose"
                    );
                    if arm {
                        let m = p.tiles.iter().find(|t| t.tile_type == "Weapon Mount").unwrap();
                        assert_eq!(m.rarity, rarity, "the arm's mount is its own rarity");
                        assert!(p.hexes.contains(&m.coord) && !p.fixed_sinks.contains(&m.coord));
                        let field: HashSet<HexCoord> = p.hexes.iter().copied().collect();
                        assert!(
                            reachable(&field, HexCoord::new(0, 0), m.coord, &p.fixed_sinks.iter().copied().collect()),
                            "the intake has a legal way to the mount"
                        );
                        let sign = if slot == BodySlot::RightArm { 1 } else { -1 };
                        assert_eq!(m.coord.r, 0);
                        assert!(m.coord.q * sign >= 4, "the mount is at the far end of the intake's ray");
                        let intake = p.tiles.iter().find(|t| t.tile_type == "Energy Intake").unwrap();
                        assert_eq!(intake.faces, vec![if sign > 0 { 0 } else { 3 }], "the intake points down the ray");
                    }
                    let dup: HashSet<_> = p.hexes.iter().collect();
                    assert_eq!(dup.len(), p.hexes.len(), "no hex twice");
                    assert!(p.hexes.len() >= last, "bigger with rarity");
                    last = p.hexes.len();
                    let bonus = if slot == BodySlot::Backpack && rarity >= 4 { MYTHIC_BACKPACK_BONUS } else { 0 };
                    assert!(
                        p.hexes.len() >= (stock.hexes.len() + rarity as usize * HEXES_PER_RARITY + bonus).min(MAX_HEXES),
                        "two more hexes a rarity step: {}",
                        p.hexes.len()
                    );
                }
            }
        }
    }

    /// How many of the field's hexes have all six neighbours in it (the fat middle of a shape).
    fn inner(p: &Part) -> usize {
        p.hexes.iter().filter(|h| (0..6).all(|d| p.hexes.contains(&h.neighbor(d)))).count()
    }

    #[test]
    fn the_reworked_makers_read_as_what_they_are_at_every_rarity() {
        // limbs and packs: they have no link layout of their own to fight the growth (a torso's links decide its shape, see the module notes)
        for slot in [BodySlot::LeftArm, BodySlot::RightArm, BodySlot::Backpack] {
            for rarity in 0..=4u8 {
                let get = |m: usize| generate(slot, rarity, m, 7).unwrap();
                // Shadow: a ring, so the ring has a hole in it (an empty hex at least four of whose neighbours are in the field)
                let shadow = get(2);
                let hollow = shadow
                    .hexes
                    .iter()
                    .flat_map(|h| (0..6).map(move |d| h.neighbor(d)))
                    .filter(|n| !shadow.hexes.contains(n))
                    .any(|n| (0..6).filter(|d| shadow.hexes.contains(&n.neighbor(*d))).count() >= 4);
                assert!(hollow || rarity < 2, "{slot:?} r{rarity}: Shadow has no hollow middle");
                // Gridwork: a honeycomb with its holes
                let grid = get(6);
                let holes = grid
                    .hexes
                    .iter()
                    .flat_map(|h| (0..6).map(move |d| h.neighbor(d)))
                    .filter(|n| !grid.hexes.contains(n))
                    .filter(|n| (0..6).filter(|d| grid.hexes.contains(&n.neighbor(*d))).count() >= 4)
                    .count();
                assert!(holes >= 1 || rarity < 2, "{slot:?} r{rarity}: Gridwork has no deliberate holes");
                // Heartwood: branches, not a clump: far less fat middle than the compact disc of Aegis
                let (tree, disc) = (get(7), get(1));
                assert!(inner(&tree) <= inner(&disc), "{slot:?} r{rarity}: Heartwood is as thick as a disc ({} vs {})", inner(&tree), inner(&disc));
                assert!(connected(&tree.hexes), "{slot:?} r{rarity}: Heartwood is in pieces");
                for m in 0..MAKERS {
                    assert!(connected(&get(m).hexes), "{slot:?} r{rarity}: {} is in pieces", MAKER_NAMES[m]);
                }
            }
        }
    }

    #[test]
    fn the_same_drop_is_always_the_same_part_and_makers_make_different_shapes() {
        let a = generate(BodySlot::Torso, 2, 3, 99).unwrap();
        assert_eq!(a, generate(BodySlot::Torso, 2, 3, 99).unwrap());
        let shapes: HashSet<Vec<(i32, i32)>> =
            (0..MAKERS).map(|m| generate(BodySlot::Torso, 4, m, 7).unwrap().hexes.iter().map(|h| (h.q, h.r)).collect()).collect();
        assert!(shapes.len() >= 7, "eight makers, {} different torsos", shapes.len());
        let seeds: HashSet<Vec<(i32, i32)>> =
            (0..8u32).map(|s| generate(BodySlot::Torso, 4, 7, s).unwrap().hexes.iter().map(|h| (h.q, h.r)).collect()).collect();
        assert!(seeds.len() >= 4, "Heartwood varies with the seed: {}", seeds.len());
    }

    #[test]
    fn a_makers_pattern_reads_in_its_shape() {
        let t = |m| generate(BodySlot::LeftArm, 4, m, 7).unwrap();
        // Aegis is the most compact, Farsight and Velocity are stretched
        let dists: Vec<f32> = (0..MAKERS).map(|m| mean_dist(&t(m))).collect();
        let compact = dists.iter().cloned().fold(f32::MAX, f32::min);
        assert!((dists[1] - compact).abs() < 0.25, "Aegis is among the tightest: {dists:?}");
        assert!(dists[0] > dists[1] + 0.25 && dists[3] > dists[1] + 0.2, "Farsight and Velocity are long: {dists:?}");
        // Prime's brick fills its bounding box far better than Heartwood's ragged tree
        let fill = |p: &Part| {
            let (q0, q1) = (p.hexes.iter().map(|h| h.q).min().unwrap(), p.hexes.iter().map(|h| h.q).max().unwrap());
            let (r0, r1) = (p.hexes.iter().map(|h| h.r).min().unwrap(), p.hexes.iter().map(|h| h.r).max().unwrap());
            p.hexes.len() as f32 / (((q1 - q0 + 1) * (r1 - r0 + 1)) as f32)
        };
        assert!(fill(&t(5)) > fill(&t(7)), "a brick is fuller than a ragged tree");
    }

    #[test]
    fn a_generated_part_fits_a_bot_the_editor_can_use_and_the_energy_runs() {
        let mine = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let mut e = crate::editor::Editor::new(mine);
        for maker in 0..MAKERS {
            let part = generate(BodySlot::LeftArm, 3, maker, 5).unwrap();
            e.replace_part(part).unwrap();
            let f = e.flow();
            let _ = f.warnings();
        }
        let arm = e.build.part(BodySlot::LeftArm).unwrap();
        let spot = arm.hexes.iter().copied().find(|h| !arm.tiles.iter().any(|t| t.coord == *h) && !arm.fixed_sinks.contains(h)).expect("a free hex");
        e.place(BodySlot::LeftArm, spot, crate::model::Tile::fresh("Amplifier", 0)).unwrap();
    }

    #[test]
    fn the_shape_of_the_field_changes_the_shape_of_the_bot() {
        let mine = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let chassis = crate::Chassis::standard();
        let cubes = |maker: usize| {
            let b = crate::share::graft(&mine, &generate(BodySlot::LeftArm, 4, maker, 7).unwrap());
            let spec = crate::body_spec(&b, &chassis);
            let mut cells: Vec<[i32; 3]> = spec.cubes.iter().map(|c| c.cell).collect();
            cells.sort();
            cells
        };
        let (needle, brick, tree) = (cubes(0), cubes(5), cubes(7));
        assert_ne!(needle, brick);
        assert_ne!(brick, tree);
        let width = |c: &Vec<[i32; 3]>, k: usize| c.iter().map(|x| x[k]).max().unwrap() - c.iter().map(|x| x[k]).min().unwrap();
        println!(
            "needle {} cubes, brick {} cubes, tree {} cubes; x-extent {} / {} / {}",
            needle.len(),
            brick.len(),
            tree.len(),
            width(&needle, 0),
            width(&brick, 0),
            width(&tree, 0)
        );
    }

    #[test]
    fn a_generated_chassis_brings_a_core_reactor_of_its_own_rarity_that_makes_energy() {
        for rarity in 0..5u8 {
            for maker in 0..MAKERS {
                let torso = generate(BodySlot::Torso, rarity, maker, 3).unwrap();
                let core = torso.tiles.iter().find(|t| t.tile_type == "Core Reactor").expect("a reactor comes with the chassis");
                assert_eq!((core.rarity, core.coord), (rarity, HexCoord::new(0, 0)));
                assert!(torso.hexes.contains(&core.coord));
                assert!(!core.faces.is_empty() && core.faces.len() <= crate::flow::max_faces("Core Reactor", rarity).max(1));
                // swapped into a bot, the new chassis powers it by itself
                let mine = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
                let b = crate::share::graft(&mine, &torso);
                assert!(crate::flow::simulate_build(&b).generated > 0.0, "r{rarity} maker {maker}");
            }
        }
        assert!(generate(BodySlot::LeftArm, 4, 0, 3).unwrap().tiles.iter().all(|t| t.tile_type != "Core Reactor"), "arms take their energy from the torso");
    }

    #[test]
    fn a_mythic_backpack_is_much_bigger_than_a_legendary_one_and_other_slots_are_unchanged() {
        for maker in 0..MAKERS {
            let size = |slot, r| generate(slot, r, maker, 9).unwrap().hexes.len();
            assert!(
                size(BodySlot::Backpack, 4) >= size(BodySlot::Backpack, 3) + MYTHIC_BACKPACK_BONUS,
                "maker {maker}: {} vs {}",
                size(BodySlot::Backpack, 4),
                size(BodySlot::Backpack, 3)
            );
            assert!(size(BodySlot::Backpack, 4) > 2 * template(BodySlot::Backpack).unwrap().hexes.len() - 4);
            // (arms grow by at least two hexes a step, and more where that is what it takes to be bigger: 2026-11-29)
            assert!(size(BodySlot::LeftArm, 4) >= size(BodySlot::LeftArm, 3) + HEXES_PER_RARITY, "arms grow");
        }
    }

    #[test]
    fn a_generated_arm_fires_the_moment_it_is_fitted() {
        let mine = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        for rarity in 0..5u8 {
            for maker in 0..MAKERS {
                let mut b = mine.clone();
                for slot in [BodySlot::LeftArm, BodySlot::RightArm] {
                    b = crate::share::graft(&b, &generate(slot, rarity, maker, 5).unwrap());
                }
                let f = crate::flow::simulate_build(&b);
                for slot in [BodySlot::LeftArm, BodySlot::RightArm] {
                    let got: f64 = f.outputs.iter().filter(|o| o.part == slot && o.kind == crate::flow::OutputKind::Weapon).map(|o| o.magnitude).sum();
                    assert!(got > 0.0, "{slot:?} r{rarity} maker {maker}: the mount gets energy");
                }
            }
        }
    }

    #[test]
    fn a_generated_chassis_powers_the_arms_it_can_reach_the_moment_it_is_fitted() {
        let mine = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        for rarity in 0..5u8 {
            for maker in 0..MAKERS {
                let b = crate::share::graft(&mine, &generate(BodySlot::Torso, rarity, maker, 5).unwrap());
                let f = crate::flow::simulate_build(&b);
                let got = |slot| f.outputs.iter().filter(|o| o.part == slot && o.kind == crate::flow::OutputKind::Weapon).map(|o| o.magnitude).sum::<f64>();
                assert!(got(BodySlot::RightArm) > 0.0, "r{rarity} maker {maker}: the right arm is powered");
                if rarity >= 2 {
                    assert!(got(BodySlot::LeftArm) > 0.0, "r{rarity} maker {maker}: and the left, once the reactor has two faces");
                }
            }
        }
    }
}

#[cfg(test)]
mod autofill_tests {
    use super::*;
    use crate::autofill::{fill_build, StockItem};

    #[test]
    fn auto_fill_never_leaves_an_arm_dead_that_was_powered_and_still_makes_the_bot_stronger() {
        let mine = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        for rarity in 2..5u8 {
            for maker in 0..MAKERS {
                let b = crate::share::graft(&mine, &generate(BodySlot::Torso, rarity, maker, 5).unwrap());
                let arms = |b: &crate::model::Build| {
                    let f = crate::flow::simulate_build(b);
                    let g = |slot| f.outputs.iter().filter(|o| o.part == slot && o.kind == crate::flow::OutputKind::Weapon).map(|o| o.magnitude).sum::<f64>();
                    (g(BodySlot::LeftArm), g(BodySlot::RightArm))
                };
                let before = arms(&b);
                assert!(before.0 > 0.0 && before.1 > 0.0, "r{rarity} {}: both arms start powered", MAKER_NAMES[maker]);
                let stock = vec![StockItem::new("Reflector", 0, 8), StockItem::new("Amplifier", 0, 8)];
                let after = arms(&fill_build(&b, &stock, None).build);
                assert!(after.0 > 0.0 && after.1 > 0.0, "r{rarity} {}: both arms still fed after the fill: {after:?}", MAKER_NAMES[maker]);
                assert!(after.0 + after.1 >= before.0 + before.1, "and no weaker: {before:?} -> {after:?}");
            }
        }
    }

    #[test]
    fn a_generated_part_makes_the_body_follow_its_layout_and_a_stock_part_keeps_its_box() {
        assert!(is_generated(&generate(BodySlot::Torso, 3, 0, 1).unwrap()));
        let mine = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        assert!(!mine.parts.iter().any(is_generated), "the stock starter is authored");
        // the same needle-shaped chassis, generated and then renamed as if authored: the generated one fills row by row, so it has fewer cubes than the box fill
        let needle = generate(BodySlot::Torso, 4, 0, 5).unwrap();
        let mut boxed = needle.clone();
        boxed.name = "authored torso".into();
        let cubes = |p: &Part| {
            let b = crate::share::graft(&mine, p);
            crate::mesh::fold_layout(&b, &crate::chassis::Style::standard()).1.len()
        };
        assert!(cubes(&needle) < cubes(&boxed), "{} vs {}", cubes(&needle), cubes(&boxed));
    }
}
