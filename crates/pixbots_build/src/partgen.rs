//! Generated components: a part's hex pattern, informed by the maker that built it (`docs/CORPS.md`).
//!
//! A drop only says which slot, what rarity, and carries a seed; the field of hexes is made here when it is fitted. Every part keeps its slot's plumbing exactly
//! (the link hexes, the Energy Intake or Torso Return, on the same coordinates as the stock part, so the energy can still get in and out) joined by a skeleton
//! of hexes, then grows outward one neighbour at a time. The hexes fold into cubes (`solid.rs`), and the next one is always the one that lies deepest in
//! the maker's own solid, so every field folds into a body:
//!
//! | maker | solid |
//! |---|---|
//! | Farsight | a tall barrel |
//! | Aegis | a broad block with cut corners |
//! | Shadow | facets meeting in edges, hollow beside the middle |
//! | Velocity | a tall, narrow ellipsoid |
//! | Keeneye | a smooth pod |
//! | Prime | a crate |
//! | Gridwork | a mitred cube on a honeycomb of holes |
//! | Heartwood | a rough, round trunk |
//!
//! A part gets two hexes more per rarity step. Everything is a pure function of (slot, rarity, maker, seed): the same drop is always the same part.

use crate::model::{BodySlot, Part};
use crate::solid::Shape;
use crate::stock::MAKERS;
use pixbots_core::hex::HexCoord;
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
    maker_of(p).is_some()
}

/// The maker of a generated part (an index into `MAKER_NAMES`).
pub fn maker_of(p: &Part) -> Option<usize> {
    MAKER_NAMES.iter().position(|m| p.name.strip_prefix(m).is_some_and(|rest| rest.starts_with(' ')))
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
    let mut p = crate::load::parse_build(TEMPLATE).ok()?.parts.into_iter().find(|p| p.slot == slot)?;
    // the way back is fitted to each finished torso (`returns::fit`), not copied from this one's hex
    p.tiles.retain(|t| t.tile_type != crate::returns::RETURN);
    // and the starter's own head turns its intake to suit its own route
    if slot == BodySlot::Head {
        p.tiles.iter_mut().filter(|t| t.tile_type == "Energy Intake").for_each(|t| t.faces.clear());
    }
    Some(p)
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

/// The hex a maker adds next: of all that touch the field, the one its solid wants most. Never one of `not`.
fn next(set: &[HexCoord], not: &HashSet<HexCoord>, shape: &Shape, seed: u32) -> Option<HexCoord> {
    let taken: HashSet<HexCoord> = set.iter().copied().collect();
    let mut pick: Option<(f32, HexCoord)> = None;
    for c in set.iter().flat_map(|h| (0..6).map(|d| h.neighbor(d))).filter(|c| !taken.contains(c) && !not.contains(c)) {
        let k = shape.cost(c, jitter(seed, c));
        if pick.is_none_or(|(b, bh)| k < b || (k == b && (c.q, c.r) < (bh.q, bh.r))) {
            pick = Some((k, c));
        }
    }
    pick.map(|p| p.1)
}

/// Grow `set` (a connected field) to `n` hexes in the maker's solid, one neighbour at a time.
fn grow(mut set: Vec<HexCoord>, n: usize, not: &HashSet<HexCoord>, shape: &Shape, seed: u32) -> Vec<HexCoord> {
    while set.len() < n {
        let Some(h) = next(&set, not, shape, seed) else { break };
        set.push(h);
    }
    set
}

/// `part` with its field grown by `extra` hexes in `maker`'s pattern. Every tile and sink stays exactly where it is (the new hexes only add room).
pub fn enlarge(part: &Part, extra: usize, maker: usize, seed: u32) -> Part {
    let mut p = part.clone();
    let n = (p.hexes.len() + extra).min(MAX_HEXES.max(p.hexes.len()));
    let shape = Shape::of(p.slot, maker % MAKERS, &p.hexes);
    p.hexes = grow(p.hexes.clone(), n, &HashSet::new(), &shape, seed);
    p.hexes.sort_by_key(|h| (h.r, h.q));
    p
}

/// The hexes further out than a torso's links on their lines: the limbs hang there, so nothing is laid beyond one.
pub(crate) fn beyond_links(p: &Part) -> HashSet<HexCoord> {
    if p.slot != BodySlot::Torso {
        return HashSet::new();
    }
    let links = p.tiles.iter().filter(|t| crate::flow::is_way_out(&t.tile_type));
    links
        .flat_map(|t| {
            let k0 = t.coord.q.abs().max(t.coord.r.abs()).max((t.coord.q + t.coord.r).abs());
            (1..=12).map(move |k| ray_hex(dir_of(t.coord), k0 + k))
        })
        .collect()
}

/// A part laid out before 2026-12-29, when a maker's parts were flat pictures, on a field that folds into a body. Every tile keeps its hex, so
/// the energy runs as it did; only the empty hexes move, and there are never fewer of them. With `all`, no old hex is given up either.
fn refit(old: &Part, all: bool) -> Option<Part> {
    let maker = maker_of(old).filter(|_| old.blocks.is_none() && !old.hexes.is_empty())?;
    let field: HashSet<HexCoord> = old.hexes.iter().copied().collect();
    let mut keep: Vec<HexCoord> = Vec::new();
    let wanted = old.fixed_sinks.iter().copied().chain(old.tiles.iter().flat_map(|t| t.cells())).chain(old.hexes.iter().copied().filter(|_| all));
    for goal in wanted.filter(|h| field.contains(h)) {
        // the shortest way there through the old field from what is kept already
        let mut from: std::collections::HashMap<HexCoord, HexCoord> = keep.iter().map(|h| (*h, *h)).collect();
        let mut todo: std::collections::VecDeque<HexCoord> = keep.iter().copied().collect();
        while let Some(h) = todo.pop_front().filter(|_| !from.contains_key(&goal)) {
            for n in (0..6).map(|d| h.neighbor(d)).filter(|n| field.contains(n)) {
                if let std::collections::hash_map::Entry::Vacant(e) = from.entry(n) {
                    e.insert(h);
                    todo.push_back(n);
                }
            }
        }
        let mut at = goal;
        while !keep.contains(&at) {
            keep.push(at);
            match from.get(&at) {
                Some(h) => at = *h,
                None => break,
            }
        }
    }
    let n = old.hexes.len().max(generate(old.slot, old.rarity, maker, 1).map_or(0, |p| p.hexes.len()));
    let shape = Shape::of(old.slot, maker, &keep);
    let mut p = old.clone();
    p.hexes = grow(keep, n, &beyond_links(old), &shape, 1);
    p.hexes.sort_by_key(|h| (h.r, h.q));
    Some(p)
}

/// A whole bot from before 2026-12-29 with its makers' parts refitted. No weapon, shield or engine may lose energy by it: if giving up empty
/// hexes would cost any, the old hexes stay and new ones only join them, and a bot that even that would weaken keeps its fields.
pub fn refit_build(old: &crate::model::Build) -> crate::model::Build {
    if !old.parts.iter().any(|p| is_generated(p) && p.blocks.is_none()) {
        return old.clone();
    }
    let energy = |b: &crate::model::Build| {
        let mut sums: std::collections::BTreeMap<(BodySlot, String), f64> = Default::default();
        for o in crate::flow::simulate_build(b).outputs {
            *sums.entry((o.part, format!("{:?}", o.kind))).or_default() += o.magnitude;
        }
        sums
    };
    let before = energy(old);
    let mut now = old.clone();
    for i in 0..old.parts.len() {
        for all in [false, true] {
            let Some(p) = refit(&old.parts[i], all) else { break };
            let mut trial = now.clone();
            trial.parts[i] = p;
            let after = energy(&trial);
            if before.iter().all(|(k, v)| after.get(k).copied().unwrap_or(0.0) >= v * 0.999) {
                now = trial;
                break;
            }
        }
    }
    now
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
    let field = grow(skeleton.clone(), n.max(skeleton.len()), &HashSet::new(), &Shape::of(BodySlot::Torso, maker, &skeleton), seed);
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
    let mut made = grown(slot, rarity.min(4), maker % MAKERS, seed);
    if let Some(p) = made.as_mut() {
        crate::returns::fit(p);
    }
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
    // (without its way back: that is fitted to the finished torso, and must not decide how far the next rarity grows)
    let Some(below) = grown(slot, rarity - 1, maker, seed) else { return Some(p) };
    // a torso's links stay on the far end of their lines (the limbs hang there): nothing is kept or added beyond one
    let beyond = beyond_links(&p);
    for h in &below.hexes {
        if !p.hexes.contains(h) && !beyond.contains(h) {
            p.hexes.push(*h);
        }
    }
    // joined, it still gains what a rarity step gives
    let step = HEXES_PER_RARITY + if slot == BodySlot::Backpack && rarity >= 4 { MYTHIC_BACKPACK_BONUS } else { 0 };
    p.hexes = grow(std::mem::take(&mut p.hexes), below.hexes.len() + step, &beyond, &Shape::of(slot, maker, &below.hexes), seed);
    // the cubes do not always follow the hexes (the chest fill follows the shape), so add a hex at a time until it is
    // bigger than the rarity below
    let need = volume_of(&below);
    let shape = Shape::of(slot, maker, &p.hexes);
    for _ in 0..40 {
        if volume_of(&p) > need {
            break;
        }
        let Some(h) = next(&p.hexes, &beyond, &shape, seed) else { break };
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
        return Some(Part {
            slot,
            rarity,
            name: format!("{} {}", MAKER_NAMES[maker], slot_word(slot)),
            hexes: field,
            fixed_sinks: sinks,
            tiles,
            blocks: None,
            grown: None,
        });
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
    let mut set = grow(set, n, &HashSet::new(), &Shape::of(slot, maker, &skeleton), seed);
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
    Some(Part { slot, rarity, name: format!("{} {}", MAKER_NAMES[maker], slot_word(slot)), hexes: set, fixed_sinks: sinks, tiles, blocks: None, grown: None })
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
                        let links: Vec<&crate::model::Tile> = p.tiles.iter().filter(|t| crate::flow::is_way_out(&t.tile_type)).collect();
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
                        let mut want: Vec<&str> = stock.tiles.iter().filter(|t| crate::flow::is_way_out(&t.tile_type)).map(|t| t.tile_type.as_str()).collect();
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

    /// The body a part folds to on its own: its hexes' cubes and the armour between them.
    fn body(p: &Part) -> HashSet<[i32; 3]> {
        let maker = maker_of(p).unwrap();
        p.hexes.iter().map(|h| crate::mesh::fold_cell(*h)).chain(crate::solid::armour(p.slot, maker, &p.hexes)).collect()
    }

    #[test]
    fn every_field_folds_into_a_deep_body_and_not_a_sheet() {
        for maker in 0..MAKERS {
            for rarity in 0..5u8 {
                for seed in 0..4 {
                    for slot in [BodySlot::Torso, BodySlot::Backpack] {
                        let p = generate(slot, rarity, maker, seed).unwrap();
                        let cells = body(&p);
                        let size = [0, 1, 2].map(|k| cells.iter().map(|c| c[k]).max().unwrap() - cells.iter().map(|c| c[k]).min().unwrap() + 1);
                        assert!(
                            size[2] >= if slot == BodySlot::Torso { 3 } else { 2 } && size[2] * 2 >= size[0],
                            "{} {slot:?} r{rarity}: {size:?} is flat",
                            MAKER_NAMES[maker]
                        );
                        assert!(size[0] <= size[1] + 4, "{} {slot:?} r{rarity}: {size:?} is a crossbar", MAKER_NAMES[maker]);
                        // seen from the front it is a body, not a cross
                        let front: HashSet<[i32; 2]> = cells.iter().map(|c| [c[0], c[1]]).collect();
                        assert!(front.len() as i32 * 2 >= size[0] * size[1], "{} {slot:?} r{rarity}: {} of {size:?}", MAKER_NAMES[maker], front.len());
                    }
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
    fn a_makers_solid_reads_in_its_shape() {
        let share = |m: usize| {
            let cells = body(&generate(BodySlot::Backpack, 4, m, 7).unwrap());
            let size = [0, 1, 2].map(|k| cells.iter().map(|c| c[k]).max().unwrap() - cells.iter().map(|c| c[k]).min().unwrap() + 1);
            (cells.len() as f32 / size.iter().product::<i32>() as f32, size[1] as f32 / size[0] as f32)
        };
        let all: Vec<(f32, f32)> = (0..MAKERS).map(share).collect();
        assert!(all[5].0 > all[3].0 && all[5].0 > all[2].0, "a crate fills its box, an ellipsoid and facets do not: {all:?}");
        assert!(all[3].1 > all[1].1 && all[0].1 > all[1].1, "Velocity and Farsight stand tall, Aegis is broad: {all:?}");
    }

    /// Every bot file the repository has from before 2026-12-29, and an old field drawn the flat way.
    #[test]
    fn an_old_part_is_refitted_without_losing_a_tile_a_hex_or_any_energy() {
        let mine = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let mut old = mine.clone();
        for p in &mut old.parts {
            // a flat row of hexes added to the side, as the needles and branches of the old layouts were
            p.name = format!("Heartwood {}", slot_word(p.slot));
            let end = *p.hexes.iter().max_by_key(|h| (h.q, h.r)).unwrap();
            p.hexes.extend((1..=5).map(|k| HexCoord::new(end.q + k, end.r)));
        }
        let text = crate::save::to_json(&old);
        assert_eq!(crate::parse_build(&text).unwrap(), old, "a bot saved today is read as it is");
        let v6 = text.replacen(&format!("\"version\": {}", crate::load::LAYOUT), "\"version\": 6", 1);
        let new = crate::parse_build(&v6).unwrap();
        assert_ne!(new, old);
        let out = |b: &crate::model::Build| crate::flow::simulate_build(b).outputs.iter().map(|o| o.magnitude).sum::<f64>();
        assert!(out(&new) >= out(&old) * 0.999);
        for (a, b) in old.parts.iter().zip(&new.parts) {
            assert_eq!((&a.tiles, &a.fixed_sinks, a.rarity, &a.name), (&b.tiles, &b.fixed_sinks, b.rarity, &b.name), "{:?}", a.slot);
            assert!(b.hexes.len() >= a.hexes.len() && connected(&b.hexes), "{:?}", a.slot);
            assert!(a.tiles.iter().flat_map(|t| t.cells()).filter(|h| a.hexes.contains(h)).all(|h| b.hexes.contains(&h)));
        }
        assert_eq!(crate::parse_build(&crate::save::to_json(&new)).unwrap(), new, "once is enough");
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
        // the same sleek chassis, generated and then renamed as if authored: the first is its maker's solid, the second the stock box
        let sleek = generate(BodySlot::Torso, 4, 3, 5).unwrap();
        let mut boxed = sleek.clone();
        boxed.name = "authored torso".into();
        let cells = |p: &Part| {
            let b = crate::share::graft(&mine, p);
            let at = b.parts.iter().position(|q| q.slot == BodySlot::Torso).unwrap();
            let placed = crate::mesh::fold_layout(&b, &crate::chassis::Style::standard()).0;
            placed[at].iter().map(|(_, c)| *c).collect::<std::collections::BTreeSet<_>>()
        };
        let (solid, stock) = (cells(&sleek), cells(&boxed));
        assert_ne!(solid, stock);
        // the solid is rounded: it leaves the corners of its own bounds empty, front and back
        let hi = |k: usize| solid.iter().map(|c| c[k]).max().unwrap();
        let lo = |k: usize| solid.iter().map(|c| c[k]).min().unwrap();
        for x in [lo(0), hi(0)] {
            for z in [lo(2), hi(2)] {
                assert!(!solid.contains(&[x, lo(1), z]), "a corner at {x}, {z}");
            }
        }
    }
}
