//! Dressing what a body kit misses (the user, 2026-12-12: cubes were sticking out of the kits; "imagine a kid dressing up their bot so it looks
//! cool"). A kit is fitted to each part's bounding box and shrink-wrapped, so an odd hex layout leaves bare cubes. Every surface cube the kit does
//! not reach gets a shell in the maker's style, and each cluster of them a flourish that fits the theme: Heartwood grows branches, Prime bolts on
//! railings and a digger bucket, Shadow stacks art deco finials, and so on. Choosing these by hand is for the paint shop's sculpting tool later.

use pixbots_dmath::Det as _;
use std::collections::{BTreeMap, BTreeSet, HashSet};

use crate::kit::{cyl, ell, glow, Rb};
use crate::mesh::{Vertex, HEX_FLAT};

type V3 = [f32; 3];
type Cell = [i32; 3];

const FACES: [Cell; 6] = [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]];
/// A face is covered by kit surface standing this far out from its cube's centre along the face's direction (at least, at most) and this close
/// to the line through the face's middle.
const COVER_OUT: (f32, f32) = (HEX_FLAT * 0.47, HEX_FLAT * 1.7);
const COVER_SIDE: f32 = HEX_FLAT * 0.47;
/// The roundest a plate's corners may be and still hide the cube under it.
const PLATE_ROUND: f32 = 0.32;
/// The corner a cut plate may lose and still hide the cube under it.
const CORNER: f32 = 0.26;
/// Cubes in one cluster for Prime's digger arm, and at most one flourish for every this many cubes of a cluster.
const BIG: usize = 3;
const PER_FLOURISH: usize = 6;

fn add(a: V3, b: V3) -> V3 {
    [a[0] + b[0], a[1] + b[1], a[2] + b[2]]
}
fn mul(a: V3, k: f32) -> V3 {
    [a[0] * k, a[1] * k, a[2] * k]
}
fn sub(a: V3, b: V3) -> V3 {
    add(a, mul(b, -1.0))
}
fn length(a: V3) -> f32 {
    (a[0] * a[0] + a[1] * a[1] + a[2] * a[2]).sqrt()
}

pub fn centre(c: &Cell, ymin: i32) -> V3 {
    [c[0] as f32 * HEX_FLAT, (c[1] - ymin) as f32 * HEX_FLAT + HEX_FLAT * 0.5, c[2] as f32 * HEX_FLAT]
}

/// What a kit leaves showing: the cubes with any outside face it does not cover, and among them those it leaves mostly showing (the ones that
/// stick out). Undersides are not looked at.
pub fn bare_cells(cells: &HashSet<Cell>, kit: &[Vertex], ymin: i32) -> (Vec<Cell>, Vec<Cell>) {
    let mut covered: HashSet<(Cell, usize)> = HashSet::new();
    for tri in kit.as_chunks::<3>().0 {
        let (a, b, c) = (tri[0].pos, tri[1].pos, tri[2].pos);
        let longest = length(sub(b, a)).max(length(sub(c, a))).max(length(sub(c, b)));
        let n = ((longest / (HEX_FLAT * 0.4)).ceil() as usize).clamp(1, 24);
        for i in 0..=n {
            for j in 0..=(n - i) {
                let (u, v) = (i as f32 / n as f32, j as f32 / n as f32);
                let p = add(a, add(mul(sub(b, a), u), mul(sub(c, a), v)));
                let near = [(p[0] / HEX_FLAT).round() as i32, ((p[1] - HEX_FLAT * 0.5) / HEX_FLAT).round() as i32 + ymin, (p[2] / HEX_FLAT).round() as i32];
                for (f, d) in FACES.iter().enumerate() {
                    for k in 0..=2 {
                        let q = [near[0] - d[0] * k, near[1] - d[1] * k, near[2] - d[2] * k];
                        if !cells.contains(&q) {
                            continue;
                        }
                        let rel = sub(p, centre(&q, ymin));
                        let along = rel[0] * d[0] as f32 + rel[1] * d[1] as f32 + rel[2] * d[2] as f32;
                        let side = (0..3).filter(|&x| d[x] == 0).map(|x| rel[x].abs()).fold(0.0, f32::max);
                        if along >= COVER_OUT.0 && along <= COVER_OUT.1 && side <= COVER_SIDE {
                            covered.insert((q, f));
                        }
                    }
                }
            }
        }
    }
    let (mut some, mut all) = (Vec::new(), Vec::new());
    for c in cells {
        let open: Vec<usize> = (0..6).filter(|&f| FACES[f][1] >= 0 && !cells.contains(&[c[0] + FACES[f][0], c[1] + FACES[f][1], c[2] + FACES[f][2]])).collect();
        let missed = open.iter().filter(|&&f| !covered.contains(&(*c, f))).count();
        if missed > 0 {
            some.push(*c);
            // mostly showing: it sticks out
            if missed * 3 >= open.len() * 2 {
                all.push(*c);
            }
        }
    }
    some.sort_unstable();
    all.sort_unstable();
    (some, all)
}

/// Cubes touching each other (faces, edges or corners), as clusters.
fn clusters(bare: &[Cell]) -> Vec<Vec<Cell>> {
    let mut left: BTreeSet<Cell> = bare.iter().copied().collect();
    let mut out = Vec::new();
    while let Some(first) = left.iter().next().copied() {
        left.remove(&first);
        let mut group = vec![first];
        let mut i = 0;
        while i < group.len() {
            let c = group[i];
            i += 1;
            for dx in -1..=1 {
                for dy in -1..=1 {
                    for dz in -1..=1 {
                        let q = [c[0] + dx, c[1] + dy, c[2] + dz];
                        if left.remove(&q) {
                            group.push(q);
                        }
                    }
                }
            }
        }
        out.push(group);
    }
    out
}

/// The maker's three colours (trim, main, dark), in `KitDef::palette` order with gaps filled.
pub fn colours(palette: [Option<V3>; 3]) -> [V3; 3] {
    let dark = [0.07, 0.08, 0.11];
    [palette[0].unwrap_or(dark), palette[1].or(palette[0]).unwrap_or(dark), palette[2].unwrap_or(dark)]
}

/// Cover the bare cubes of one part in `kit`'s style. `dressed` is the kit geometry already on the part; new pieces go on the end of `out`.
/// `edges`: how the maker cuts this part; `gone`: cubes that are lost (they get no plate); `tall`: whether a plate may span rows (not on a leg, where it would tear at a joint).
#[allow(clippy::too_many_arguments)]
pub fn dress(
    kit: &str,
    edges: crate::kit::Edges,
    cells: &HashSet<Cell>,
    gone: &HashSet<Cell>,
    tall: bool,
    dressed: &[Vertex],
    ymin: i32,
    col: [V3; 3],
    out: &mut Vec<Vertex>,
) {
    crate::kit::with_edges(edges, || dress_with(kit, cells, gone, tall, dressed, ymin, col, out));
}

/// The most cubes one large panel spans, across and up: bark runs tall and narrow, machined panels broad.
fn panel_span(kit: &str) -> [i32; 2] {
    if kit == "heartwood" {
        [2, 6]
    } else {
        [4, 5]
    }
}

/// The few large pieces a broad stretch of bare cubes wears, before the small plates see to what is left: boxes of cubes, (lowest, highest). A piece may
/// reach over a small gap in the hex layout (at most a quarter of it), or an open layout would come out as a wall of little squares. `bare` is sorted.
fn panels(bare: &[Cell], cells: &HashSet<Cell>, span: [i32; 2]) -> Vec<(Cell, Cell)> {
    let columns: BTreeSet<[i32; 2]> = cells.iter().map(|c| [c[0], c[1]]).collect();
    // each column's outermost bare cube at the back: a piece lies on one layer, so a deep, stepped pack keeps its steps
    let mut layer: BTreeMap<[i32; 2], i32> = BTreeMap::new();
    for c in bare {
        let far = layer.entry([c[0], c[1]]).or_insert(c[2]);
        *far = c[2].max(*far);
    }
    let all: BTreeSet<[i32; 2]> = layer.keys().copied().collect();
    let mut left = all.clone();
    let mut out = Vec::new();
    loop {
        // (score, then the first found: the same bot is always dressed the same way)
        let mut best: Option<(i32, [i32; 2], [i32; 2])> = None;
        for lo in &left {
            let on = layer.get(lo);
            for w in 0..span[0] {
                for h in 0..span[1] {
                    let (mut fresh, mut again, mut gaps) = (0, 0, 0);
                    for x in lo[0]..=lo[0] + w {
                        for y in lo[1]..=lo[1] + h {
                            if left.contains(&[x, y]) && layer.get(&[x, y]) == on {
                                fresh += 1;
                            } else if columns.contains(&[x, y]) {
                                again += 1;
                            } else {
                                gaps += 1;
                            }
                        }
                    }
                    let score = fresh * 4 - again * 2 - gaps * 5;
                    if fresh >= 3 && gaps * 4 <= (w + 1) * (h + 1) && best.is_none_or(|b| score > b.0) {
                        best = Some((score, *lo, [lo[0] + w, lo[1] + h]));
                    }
                }
            }
        }
        let Some((score, lo, hi)) = best else { break };
        if score <= 0 {
            break;
        }
        let inside = |c: &[i32]| (lo[0]..=hi[0]).contains(&c[0]) && (lo[1]..=hi[1]).contains(&c[1]);
        let Some(far) = layer.get(&lo).copied() else { break };
        let under: Vec<[i32; 2]> = left.iter().filter(|c| inside(&c[..]) && layer.get(*c) == Some(&far)).copied().collect();
        // as deep as every column under it goes without a break (a body two cubes deep is covered front and back by one piece)
        let goes = |c: &[i32; 2]| (0..).take_while(|k| bare.binary_search(&[c[0], c[1], far - k]).is_ok()).count() as i32;
        let deep = under.iter().map(goes).min().unwrap_or(1).max(1);
        left.retain(|c| !under.contains(c));
        out.push(([lo[0], lo[1], far - deep + 1], [hi[0], hi[1], far]));
    }
    out
}

/// Lay the large pieces and take the cubes under them off `bare`. They go over cubes the kit leaves mostly showing (`sticking`), and over
/// any bare part of the back, which no kit dresses; one laid over a half-dressed chest would be a lump on it. Laid out for the whole part, lost cubes
/// too, so a hit never shuffles the pieces: what hung on a lost cube is cut away later.
fn lay_large(kit: &str, bare: &mut Vec<Cell>, sticking: &[Cell], cells: &HashSet<Cell>) -> Vec<(Cell, Cell)> {
    let back = |c: &&Cell| !cells.contains(&[c[0], c[1], c[2] + 1]);
    let open: BTreeSet<Cell> = sticking.iter().chain(bare.iter().filter(back)).copied().collect();
    let large = panels(&open.into_iter().collect::<Vec<_>>(), cells, panel_span(kit));
    bare.retain(|c| !large.iter().any(|(lo, hi)| (0..3).all(|k| (lo[k]..=hi[k]).contains(&c[k]))));
    large
}

/// The fewest cubes one shaped shell is drawn for: less than this and a plate does.
const SHELL_LEAST: usize = 6;

/// The broad stretches of bare back that wear one shaped shell each (`kit_back`), as (columns, nearest and furthest layer), and their cubes taken
/// off `bare`. Columns within two of each other on one layer are one stretch. Laid out for the whole part, lost cubes too.
fn lay_shells(bare: &mut Vec<Cell>, sticking: &[Cell], cells: &HashSet<Cell>) -> Vec<(Vec<[i32; 2]>, i32, i32)> {
    let mut layers: BTreeMap<i32, BTreeSet<[i32; 2]>> = BTreeMap::new();
    // a pack wears one shell over its body, from the last broad layer to the front; a lone cube further out stands out of it
    let pack = cells.iter().all(|c| c[2] > 0).then(|| {
        let mut deep: BTreeMap<i32, usize> = BTreeMap::new();
        cells.iter().for_each(|c| *deep.entry(c[2]).or_default() += 1);
        let broad = deep.values().max().copied().unwrap_or(0).div_ceil(2);
        let far = deep.iter().rev().find(|(_, n)| **n >= broad).map_or(0, |(z, _)| *z);
        (deep.keys().next().copied().unwrap_or(0), far)
    });
    if let Some((near, far)) = pack {
        let columns: BTreeSet<[i32; 2]> = cells.iter().filter(|c| c[2] == far || c[2] + 1 == far).map(|c| [c[0], c[1]]).collect();
        // (its thick part: a column one cube deep is a hex standing out sideways)
        let thick = |c: &[i32; 2]| (near..=far).filter(|z| cells.contains(&[c[0], c[1], *z])).count() >= 2 || near == far;
        layers.insert(far, columns.into_iter().filter(thick).collect());
    } else {
        for c in sticking.iter().filter(|c| !cells.contains(&[c[0], c[1], c[2] + 1])) {
            layers.entry(c[2]).or_default().insert([c[0], c[1]]);
        }
    }
    let mut out = Vec::new();
    for (far, mut left) in layers {
        while let Some(first) = left.pop_first() {
            let mut group = vec![first];
            let mut i = 0;
            while i < group.len() {
                let c = group[i];
                i += 1;
                for dx in -2..=2 {
                    for dy in -2..=2 {
                        group.extend(left.take(&[c[0] + dx, c[1] + dy]));
                    }
                }
            }
            if group.len() < SHELL_LEAST || !crate::kit_back::fits(&group) {
                continue;
            }
            group.sort_unstable();
            // as deep as every column goes without a break
            let goes = |c: &[i32; 2]| (0..).take_while(|k| cells.contains(&[c[0], c[1], far - k])).count() as i32;
            let near = pack.map_or_else(|| far + 1 - group.iter().map(goes).min().unwrap_or(1).max(1), |(near, _)| near);
            bare.retain(|c| !((near..=far).contains(&c[2]) && group.binary_search(&[c[0], c[1]]).is_ok()));
            out.push((group, near, far));
        }
    }
    out
}

/// One large piece in the maker's style: `p` its middle, `h` its half size.
/// `front`: whether its front shows too (a pack's lies against the body).
fn panel(kit: &str, p: V3, h: V3, front: bool, col: [V3; 3], o: &mut Vec<Vertex>) {
    let [trim, main, dark] = col;
    // a line laid across the piece, or up it
    let across = |o: &mut Vec<Vertex>, y: f32, thick: f32, c: V3| Rb::new([p[0], p[1] + y, p[2]], [h[0] + 0.12, thick, h[2] + 0.12]).r(0.1).n(1).col(o, c);
    let upright = |o: &mut Vec<Vertex>, thick: f32, c: V3| Rb::new(p, [thick, h[1] + 0.05, h[2] + 0.1]).r(0.05).n(1).col(o, c);
    match kit {
        "heartwood" => {
            // a slab of trunk under long curved ridges of bark, no two the same length
            Rb::new(p, h).r(0.9).n(5).col(o, dark);
            let n = ((h[0] * 2.0 / 2.6).round() as i32).max(1);
            for k in 0..n {
                let t = (k as f32 + 0.5) / n as f32 * 2.0 - 1.0;
                let long = h[1] * [1.14, 0.96, 1.05][k.rem_euclid(3) as usize];
                let y = p[1] + h[1] * if k % 2 == 0 { 0.06 } else { -0.06 };
                let c = if k % 3 == 1 { mul(add(main, dark), 0.5) } else { main };
                for side in if front { &[-1.0f32, 1.0][..] } else { &[1.0] } {
                    ell(o, [p[0] + t * (h[0] - 0.45), y, p[2] + side * (h[2] - 0.35)], [h[0] / n as f32 * 1.12, long, 0.85], [0.0, 0.0, t * -0.07], false, c);
                }
            }
        }
        "aegis" => {
            Rb::new(p, h).r(0.8).col(o, main);
            across(o, h[1] * 0.45, 0.22, trim);
        }
        "farsight" => {
            let n = (h[0].max(h[1]) / HEX_FLAT * 2.0).ceil() as usize;
            camouflage(Rb::new(p, h).r(0.6).n(n), 7, col, o);
        }
        "velocity" => {
            Rb::new(p, h).r(0.7).col(o, trim);
            across(o, -h[1] * 0.5, 0.16, main);
        }
        "keeneye" => {
            Rb::new(p, h).r(1.0).n(6).col(o, trim);
            across(o, h[1] * 0.35, 0.08, dark);
        }
        "prime" => {
            Rb::new(p, h).r(0.4).col(o, trim);
            across(o, -h[1] * 0.55, 0.45, dark);
        }
        "shadow" => {
            Rb::new(p, h).r(0.8).col(o, dark);
            across(o, h[1] * 0.4, 0.09, trim);
        }
        "gridwork" => {
            Rb::new(p, h).r(0.6).col(o, trim);
            let lit = glow([1.0, 0.62, 0.12]);
            across(o, 0.0, 0.06, lit);
            upright(o, 0.06, lit);
        }
        _ => Rb::new(p, h).r(0.6).col(o, main),
    }
}

/// The most cubes one plate spans each way.
const PLATE_SPAN: i32 = 3;

/// Join neighbouring bare cubes into boxes, so a run of them wears one plate and not a row of bricks: (lowest cube, highest cube).
fn plates(bare: &[Cell], span: Cell) -> Vec<(Cell, Cell)> {
    let mut left: BTreeSet<Cell> = bare.iter().copied().collect();
    let mut out = Vec::new();
    while let Some(lo) = left.iter().next().copied() {
        let mut hi = lo;
        for axis in [0usize, 2, 1] {
            while hi[axis] - lo[axis] + 1 < span[axis] {
                let mut to = hi;
                to[axis] += 1;
                let mut from = lo;
                from[axis] = to[axis];
                let whole = (from[0]..=to[0]).all(|x| (from[1]..=to[1]).all(|y| (from[2]..=to[2]).all(|z| left.contains(&[x, y, z]))));
                if !whole {
                    break;
                }
                hi = to;
            }
        }
        for x in lo[0]..=hi[0] {
            for y in lo[1]..=hi[1] {
                for z in lo[2]..=hi[2] {
                    left.remove(&[x, y, z]);
                }
            }
        }
        out.push((lo, hi));
    }
    out
}

#[allow(clippy::too_many_arguments)]
fn dress_with(kit: &str, cells: &HashSet<Cell>, gone: &HashSet<Cell>, tall: bool, dressed: &[Vertex], ymin: i32, col: [V3; 3], out: &mut Vec<Vertex>) {
    let (mut bare, mut sticking) = bare_cells(cells, dressed, ymin);
    if tall {
        for (columns, near, far) in lay_shells(&mut bare, &sticking, cells) {
            let z = [near as f32 * HEX_FLAT - HEX_FLAT * 0.5, far as f32 * HEX_FLAT + HEX_FLAT * 0.5];
            crate::kit_back::shell(kit, &columns, z, ymin, col, out);
        }
        let left: Vec<Cell> = sticking.iter().filter(|c| bare.binary_search(c).is_ok()).copied().collect();
        for (lo, hi) in lay_large(kit, &mut bare, &left, cells) {
            let mid = mul(add(centre(&lo, ymin), centre(&hi, ymin)), 0.5);
            let half = [0, 1, 2].map(|k| (hi[k] - lo[k]) as f32 * HEX_FLAT * 0.5 + HEX_FLAT * 0.5 + [0.35, 0.35, 0.75][k]);
            panel(kit, mid, half, cells.iter().any(|c| c[2] <= 0), col, out);
        }
    }
    bare.retain(|c| !gone.contains(c));
    sticking.retain(|c| !gone.contains(c));
    let span = [PLATE_SPAN, if tall { PLATE_SPAN } else { 1 }, PLATE_SPAN];
    for (lo, hi) in plates(&bare, span) {
        let mid = mul(add(centre(&lo, ymin), centre(&hi, ymin)), 0.5);
        shell(kit, mid, [0, 1, 2].map(|k| (hi[k] - lo[k]) as f32 * HEX_FLAT * 0.5 + HEX_FLAT * 0.56), &lo, col, out);
    }
    // the middle of the part, to point flourishes outward
    let mut mid = cells.iter().fold([0.0; 3], |a, c| add(a, centre(c, ymin)));
    mid = mul(mid, 1.0 / cells.len() as f32);
    // flourishes are for what really sticks out: a cube the kit half covers only gets its plate
    for group in clusters(&sticking) {
        let mut tips: Vec<Cell> = group.clone();
        tips.sort_by(|a, b| length(sub(centre(b, ymin), mid)).total_cmp(&length(sub(centre(a, ymin), mid))).then(a.cmp(b)));
        let wanted = group.len().div_ceil(PER_FLOURISH);
        let mut used: Vec<Cell> = Vec::new();
        for t in tips {
            if used.len() >= wanted {
                break;
            }
            // flourishes stand on a free face, apart from each other
            if used.iter().any(|u| (0..3).map(|k| (u[k] - t[k]).abs()).max().unwrap_or(0) < 3) {
                continue;
            }
            let p = centre(&t, ymin);
            let away = sub(p, mid);
            let free = FACES.iter().filter(|d| !cells.contains(&[t[0] + d[0], t[1] + d[1], t[2] + d[2]]));
            // outward, and sideways or back before upward: nothing stands in the player's line of sight over the bot
            let score = |d: &Cell| {
                d[0] as f32 * away[0] + d[2] as f32 * away[2] + if d[1] > 0 { -4.0 } else { d[1] as f32 * away[1] * 0.3 } + if d[2] < 0 { -2.0 } else { 0.0 }
            };
            let Some(dir) = free.max_by(|a, b| score(a).total_cmp(&score(b))) else { continue };
            let dir = [dir[0] as f32, dir[1] as f32, dir[2] as f32];
            // (a large piece stands further out in front and behind than a plate does)
            let out_by = if tall && dir[2] != 0.0 { HEX_FLAT * 0.85 } else { HEX_FLAT * 0.55 };
            flourish(kit, add(p, mul(dir, out_by)), dir, group.len() >= BIG && used.is_empty(), col, out);
            used.push(t);
        }
    }
}

/// Farsight's own camouflage, in the colours this bot is painted.
fn camouflage(piece: Rb, seed: i32, col: [V3; 3], o: &mut Vec<Vertex>) {
    let [trim, main, dark] = col;
    piece.paint(o, &|f, i, j| match crate::kit::marpat(f, i, j, seed)[0] {
        x if x > 0.5 => trim,
        x if x > 0.31 => main,
        _ => dark,
    });
}

/// The plate over a box of bare cubes: `p` its middle, `h` its half size, `cell` its lowest cube.
fn shell(kit: &str, p: V3, h: V3, cell: &Cell, col: [V3; 3], o: &mut Vec<Vertex>) {
    let [trim, main, dark] = col;
    let odd = (cell[0] + cell[1] + cell[2]).rem_euclid(2) == 1;
    let belt = |o: &mut Vec<Vertex>, thick: f32, c: V3| Rb::new(p, [h[0] + 0.1, thick, h[2] + 0.1]).r(0.1).n(1).col(o, c);
    let third = cell[1].rem_euclid(3) == 0;
    // a painted pattern's cells stay about the same size on a big plate
    let grid = |n: usize| n * (h[0].max(h[1]).max(h[2]) / HEX_FLAT).ceil().max(1.0) as usize;
    match kit {
        "aegis" => {
            Rb::new(p, h).r(CORNER).col(o, main);
            if third {
                belt(o, 0.2, trim);
            }
        }
        "farsight" => camouflage(Rb::new(p, h).r(CORNER).n(grid(2)), cell[0] * 5 + cell[1], col, o),
        "velocity" => {
            Rb::new(p, h).r(CORNER).col(o, trim);
            if odd {
                belt(o, 0.16, main);
            }
        }
        "keeneye" => Rb::new(p, h).r(0.55).n(4).col(o, if odd { trim } else { trim.map(|c| c * 0.93) }),
        "prime" => {
            Rb::new(p, h).r(CORNER).col(o, trim);
            if odd {
                belt(o, 0.3, dark);
            }
        }
        "shadow" => {
            Rb::new(p, h).r(CORNER).col(o, dark);
            if third {
                belt(o, 0.12, trim); // one gold inlay every third row: lacquer first, gold second
            }
        }
        "gridwork" => {
            Rb::new(p, h).r(CORNER).col(o, trim);
            let lit = glow([1.0, 0.62, 0.12]);
            belt(o, 0.05, lit);
            Rb::new(p, [0.05, h[1] + 0.04, h[2] + 0.04]).r(0.02).n(1).col(o, lit);
        }
        _ => {
            // heartwood: ridged bark
            Rb::new(p, h).r(PLATE_ROUND).n(4).paint(o, &|_, i, _| if i % 3 == 0 { dark } else { main });
        }
    }
}

/// The piece that makes a protrusion look meant: `p` is on the cube's free face, `d` points away from the bot, `big` for the head of a large cluster.
fn flourish(kit: &str, p: V3, d: V3, big: bool, col: [V3; 3], o: &mut Vec<Vertex>) {
    let [trim, main, dark] = col;
    let up = [0.0f32, 1.0, 0.0];
    // two directions across the face
    let a = if d[1].abs() > 0.5 { [1.0, 0.0, 0.0] } else { up };
    let b = [d[1] * a[2] - d[2] * a[1], d[2] * a[0] - d[0] * a[2], d[0] * a[1] - d[1] * a[0]];
    let at = |out: f32, along: f32, across: f32| add(p, add(mul(d, out), add(mul(a, along), mul(b, across))));
    match kit {
        "aegis" => {
            // a round boss with a spike through it
            Rb::new(at(0.2, 0.0, 0.0), [0.2 + 0.7 * (1.0 - d[0].abs()), 0.2 + 0.7 * (1.0 - d[1].abs()), 0.2 + 0.7 * (1.0 - d[2].abs())]).r(0.3).col(o, trim);
            cyl(o, at(0.3, 0.0, 0.0), at(1.1, 0.0, 0.0), 0.22, 6, main);
            ell(o, at(1.2, 0.0, 0.0), [0.18; 3], [0.0; 3], false, trim);
        }
        "farsight" => {
            // a clip-on scope and a whip antenna
            cyl(o, at(0.25, 0.0, -0.7), at(0.25, 0.0, 0.7), 0.32, 8, dark);
            ell(o, at(0.25, 0.0, 0.75), [0.26; 3], [0.0; 3], false, glow([0.4, 0.9, 0.7]));
            cyl(o, at(0.1, 0.4, 0.0), at(1.4, 1.2, 0.2), 0.06, 5, dark);
        }
        "velocity" => {
            // a swept fin and a little thruster
            for k in 0..3 {
                let f = k as f32;
                cyl(o, at(0.1, -0.5 + f * 0.25, 0.0), at(1.7 - f * 0.35, 0.3 + f * 0.45, 0.0), 0.14, 5, if k == 0 { main } else { trim });
            }
            cyl(o, at(0.0, -0.8, 0.0), at(0.55, -0.8, 0.0), 0.34, 8, dark);
            ell(o, at(0.6, -0.8, 0.0), [0.22; 3], [0.0; 3], false, glow([1.0, 0.55, 0.15]));
        }
        "keeneye" => {
            // a sensor dome on a stalk
            cyl(o, at(0.0, 0.0, 0.0), at(0.8, 0.3, 0.0), 0.14, 6, main);
            ell(o, at(1.0, 0.45, 0.0), [0.75, 0.22, 0.75], [0.0; 3], false, trim);
            ell(o, at(1.0, 0.65, 0.0), [0.25; 3], [0.0; 3], false, dark);
        }
        "prime" => {
            if big {
                // a digger arm: boom, stick, two hydraulic rams and a toothed bucket
                let (root, elbow, wrist) = (at(0.0, 0.3, 0.0), at(1.7, 1.3, 0.0), at(2.8, -0.2, 0.0));
                cyl(o, root, elbow, 0.28, 6, trim);
                cyl(o, elbow, wrist, 0.22, 6, trim);
                for j in [elbow, wrist] {
                    ell(o, j, [0.34; 3], [0.0; 3], false, dark);
                }
                cyl(o, at(0.1, -0.6, 0.0), at(1.3, 0.7, 0.0), 0.12, 5, [0.75, 0.78, 0.82]);
                cyl(o, at(1.2, 1.6, 0.0), at(2.6, 0.4, 0.0), 0.1, 5, [0.75, 0.78, 0.82]);
                Rb::new(at(2.9, -0.75, 0.0), [0.6, 0.45, 0.7]).r(0.2).taper(1.25, 1.1).col(o, trim);
                for k in -1..=1 {
                    cyl(o, at(3.3, -1.1, k as f32 * 0.45), at(3.7, -1.4, k as f32 * 0.45), 0.1, 4, dark);
                }
            } else {
                // a safety railing
                for side in [-0.85f32, 0.85] {
                    cyl(o, at(0.0, 0.0, side), at(1.25, 0.0, side), 0.17, 6, dark);
                }
                for h in [0.55f32, 0.95] {
                    cyl(o, at(h * 1.3, 0.0, -1.1), at(h * 1.3, 0.0, 1.1), 0.17, 6, trim);
                }
                ell(o, at(1.5, 0.0, 0.0), [0.34; 3], [0.0; 3], false, glow([1.0, 0.6, 0.1]));
            }
        }
        "shadow" => {
            // a stealth aircraft's blister: a low dark wedge with a violet edge
            let half = |w: f32, t: f32| [0, 1, 2].map(|k| if d[k].abs() > 0.5 { t } else { w });
            Rb::new(at(0.2, 0.0, 0.0), half(0.8, 0.32)).r(0.4).col(o, dark);
            if big {
                Rb::new(at(0.1, -0.7, 0.0), half(0.55, 0.3)).r(0.1).col(o, main);
            }
        }
        "gridwork" => {
            // a projected shard: a glowing frame floating off the cube
            let lit = glow([1.0, 0.62, 0.12]);
            let corners = [at(1.0, 0.6, 0.0), at(1.0, 0.0, 0.6), at(1.0, -0.6, 0.0), at(1.0, 0.0, -0.6)];
            for k in 0..4 {
                cyl(o, corners[k], corners[(k + 1) % 4], 0.07, 4, lit);
                cyl(o, corners[k], at(1.7, 0.0, 0.0), 0.05, 4, lit);
            }
            ell(o, at(1.0, 0.0, 0.0), [0.24; 3], [0.0; 3], false, trim);
        }
        _ => {
            // heartwood: a forked branch in leaf
            let leaf = trim;
            let fork = at(0.9, 0.5, 0.0);
            cyl(o, at(-0.2, 0.0, 0.0), fork, 0.3, 6, dark);
            for (tip, r) in [(at(2.0, 1.4, 0.5), 0.16f32), (at(2.1, 0.2, -0.7), 0.14)] {
                cyl(o, fork, tip, r, 5, dark);
                for k in 0..3 {
                    let t = k as f32 * 2.09;
                    ell(o, add(tip, [t.dcos() * 0.45, 0.2 * k as f32, t.dsin() * 0.45]), [0.55, 0.3, 0.75], [t, 0.5, 0.0], false, leaf);
                }
            }
            if big {
                cyl(o, fork, at(1.1, -1.8, 0.2), 0.08, 4, dark);
                ell(o, at(1.1, -1.9, 0.2), [0.25, 0.45, 0.15], [0.0; 3], false, leaf);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_surface_cube_a_kit_misses_is_covered_in_each_makers_style() {
        // a block with a long arm of cubes sticking out, and no kit geometry on it at all
        let mut cells: HashSet<Cell> = HashSet::new();
        for x in 0..3 {
            for y in 0..3 {
                for z in 0..3 {
                    cells.insert([x, y, z]);
                }
            }
        }
        for x in 3..9 {
            cells.insert([x, 1, 1]);
        }
        let (bare, sticking) = bare_cells(&cells, &[], 0);
        // the middle cube and the one the arm grows from are buried; the middle of the underside shows only its underside
        assert_eq!(bare.len(), cells.len() - 3);
        assert_eq!(sticking, bare, "with no kit at all, every showing cube sticks out");
        let mut shapes = Vec::new();
        for k in crate::kit::kits() {
            let mut out = Vec::new();
            dress(k.id, crate::kit::edges_of(k.id), &cells, &HashSet::new(), true, &[], 0, colours(k.palette), &mut out);
            assert!(!out.is_empty() && out.len() % 3 == 0, "{}", k.id);
            let left = bare_cells(&cells, &out, 0).0;
            assert!(left.is_empty(), "{}: still bare: {left:?}", k.id);
            assert!(out.iter().all(|v| v.pos.iter().all(|x| x.is_finite())), "{}", k.id);
            shapes.push(out.len());
        }
        shapes.dedup();
        assert!(shapes.len() > 3, "the makers do not all build the same thing");
    }

    #[test]
    fn a_plates_corners_hide_the_cube_under_it() {
        for kit in ["aegis", "farsight", "velocity", "keeneye", "prime", "shadow", "gridwork", "heartwood"] {
            let mut v = Vec::new();
            crate::kit::with_edges(crate::kit::edges_of(kit), || shell(kit, [0.0; 3], [HEX_FLAT * 0.56; 3], &[0, 0, 0], colours([None; 3]), &mut v));
            // looking out from the cube's corner along its diagonal, there must be plate in the way
            let (from, dir) = ([HEX_FLAT * 0.49 - 0.02; 3], [0.577f32, 0.578, 0.576]);
            let cross = |a: V3, b: V3| [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]];
            let dot = |a: V3, b: V3| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
            let hidden = v.as_chunks::<3>().0.iter().any(|t| {
                let (e1, e2) = (sub(t[1].pos, t[0].pos), sub(t[2].pos, t[0].pos));
                let h = cross(dir, e2);
                let det = dot(e1, h);
                if det.abs() < 1e-9 {
                    return false;
                }
                let s = sub(from, t[0].pos);
                let (u, q) = (dot(s, h) / det, cross(s, e1));
                let w = dot(dir, q) / det;
                u >= 0.0 && w >= 0.0 && u + w <= 1.0 && dot(e2, q) / det > 0.0
            });
            assert!(hidden, "{kit}: the cube's corner stands out of its plate");
        }
    }

    /// The pack of the owner's own bot (2026-12-27), from the top row down: an open, ragged hex layout one cube deep.
    const RAGGED_PACK: [&str; 9] = [".....#.#.", ".....###.", "...#....#", "##.#.####", "..#####..", ".#######.", "..####.#.", ".....#...", "......#.."];

    #[test]
    fn a_ragged_pack_wears_a_few_large_pieces_and_no_wall_of_little_squares() {
        let cells: HashSet<Cell> = RAGGED_PACK
            .iter()
            .enumerate()
            .flat_map(|(y, row)| row.chars().enumerate().filter(|(_, c)| *c == '#').map(move |(x, _)| [x as i32, 8 - y as i32, 1]))
            .collect();
        assert_eq!(cells.len(), 33);
        for k in crate::kit::kits() {
            let (mut bare, sticking) = bare_cells(&cells, &[], 0);
            let large = lay_large(k.id, &mut bare, &sticking, &cells);
            let small = plates(&bare, [PLATE_SPAN; 3]);
            assert!(large.len() >= 3 && large.len() + small.len() <= 14, "{}: {} large pieces and {} small", k.id, large.len(), small.len());
            // and none of its cubes is left without a piece
            let under = |c: &Cell| large.iter().chain(&small).any(|(lo, hi)| (0..3).all(|a| (lo[a]..=hi[a]).contains(&c[a])));
            assert!(cells.iter().all(under), "{}", k.id);
            println!("{} pack: {} large, {} small", k.id, large.len(), small.len());
        }
    }

    #[test]
    fn a_large_piece_lies_on_one_layer_of_a_stepped_pack() {
        // four by four cubes, the right half standing three cubes further out
        let cells: HashSet<Cell> = (0..4).flat_map(|x| (0..4).flat_map(move |y| (1..=if x < 2 { 1 } else { 4 }).map(move |z| [x, y, z]))).collect();
        let (mut bare, sticking) = bare_cells(&cells, &[], 0);
        let large = lay_large("aegis", &mut bare, &sticking, &cells);
        assert!(large.contains(&([0, 0, 1], [1, 3, 1])), "{large:?}");
        for (lo, hi) in &large {
            assert!((lo[0]..=hi[0]).all(|x| (lo[2]..=hi[2]).all(|z| cells.contains(&[x, lo[1], z]))), "a piece fills the step: {lo:?} {hi:?}");
        }
    }

    #[test]
    fn a_lost_cube_never_moves_the_large_pieces() {
        let cells: HashSet<Cell> = (0..4).flat_map(|x| (0..5).map(move |y| [x, y, 0])).collect();
        let dressed = |gone: &[Cell]| {
            let mut out = Vec::new();
            let gone = gone.iter().copied().collect();
            dress("aegis", crate::kit::edges_of("aegis"), &cells, &gone, true, &[], 0, colours([None; 3]), &mut out);
            out.iter().take(300).map(|v| v.pos).collect::<Vec<_>>()
        };
        assert_eq!(dressed(&[]), dressed(&[[1, 1, 0]]));
    }

    #[test]
    fn plates_join_cubes_but_never_reach_over_a_gap() {
        let row: Vec<Cell> = (0..7).filter(|x| *x != 4).map(|x| [x, 0, 0]).collect();
        assert_eq!(plates(&row, [3; 3]), [([0, 0, 0], [2, 0, 0]), ([3, 0, 0], [3, 0, 0]), ([5, 0, 0], [6, 0, 0])]);
        assert_eq!(plates(&[[0, 0, 0], [0, 1, 0]], [3, 1, 3]).len(), 2, "a leg's plates never span two rows");
    }

    #[test]
    fn a_cube_the_kit_already_covers_is_left_alone() {
        let cells: HashSet<Cell> = [[0, 0, 0]].into_iter().collect();
        let mut kit = Vec::new();
        Rb::new(centre(&[0, 0, 0], 0), [1.3; 3]).col(&mut kit, [1.0; 3]);
        assert!(bare_cells(&cells, &kit, 0).0.is_empty());
    }
}
