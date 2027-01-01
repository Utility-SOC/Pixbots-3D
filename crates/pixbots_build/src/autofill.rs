//! Auto-fill: lay the connecting tiles of one part (reflectors, amplifiers, infusers, and a weapon mount if there is none) from a stock, so the energy
//! the part receives is carried as far as it will go.
//!
//! **Why it is built this way.** G's solver grew a spanning tree and then tried to repair it, so connections were made but not optimised, and a
//! deliberately long path (one that winds back and forth so more amplifiers sit on it) almost never came out. The physics here makes the problem
//! simple to state: a packet travels in a straight line (an empty hex costs 5 %), a Reflector turns it by its rotation, and an Amplifier on the line
//! multiplies it, so *the more amplifiers on the way to the weapon the better*, and amplifiers never change direction. So this module
//! 1. **searches routes**: a depth-first search over straight runs and reflector turns from each energy source to a sink (a weapon mount, or for a
//!    peripheral part's return the link back to the torso), bounded by the reflectors in stock and a node budget, never crossing itself or an earlier
//!    route; it keeps the routes with the most free hexes to put amplifiers on, which is how winding routes come out on purpose;
//! 2. **builds** each candidate (reflectors at the turns, the best amplifiers along the run, optionally infusers first so what they add is amplified);
//! 3. **judges every candidate with the real simulator** (`flow::simulate_part`, G's own engine), never with a guess, and keeps the best.
//!
//! Guarantees (tests): it only ever adds tiles on free hexes of the part, never more than the stock holds, never lifts or moves a tile; the result
//! never scores below the part it was given (it hands the part back unchanged otherwise); the same inputs always give the same part.

use crate::flow::{self, OutputKind};
use crate::model::{BodySlot, Build, Part, Tile};
use crate::shots::{self, shot_tuning};
use pixbots_core::hex::HexCoord;
use pixbots_core::hexgrid_sim::Packet;
use std::collections::{HashMap, HashSet};

/// A line of the stock: `count` tiles of a type and rarity.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct StockItem {
    pub tile_type: String,
    pub rarity: u8,
    pub count: u32,
}

impl StockItem {
    pub fn new(tile_type: &str, rarity: u8, count: u32) -> Self {
        Self { tile_type: tile_type.to_string(), rarity, count }
    }
}

/// What the part is for.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Goal {
    /// Energy into weapon mounts (a torso or an arm).
    Weapons,
    /// Energy out through the links back to the torso (a head or backpack that conditions energy and returns it).
    Returns,
}

#[derive(Clone)]
pub struct Options {
    pub goal: Goal,
    /// The packets handed to this part by the torso (a peripheral part); empty for a part with its own reactor.
    pub incoming: Vec<Packet>,
    /// Count energy of this element extra (a share of 1 doubles its worth) and let infusers be set to it.
    pub want_elem: Option<u8>,
    /// Search budget: nodes visited per route search, and candidates judged by the simulator per route.
    pub max_nodes: usize,
    pub keep: usize,
    /// At most this many reflectors / amplifiers for this part (a whole-build fill shares the stock out between its parts).
    pub max_turns: Option<usize>,
    pub max_amps: Option<usize>,
    /// Judge candidates by the whole build this part belongs to (the part is swapped into a copy and the whole bot simulated), not by the part alone:
    /// what a torso hands on to a limb, or a head returns, is then worth exactly what the weapons downstream make of it.
    pub context: Option<Build>,
}

impl Options {
    pub fn new(goal: Goal) -> Self {
        Self { goal, incoming: Vec::new(), want_elem: None, max_nodes: 15_000, keep: 16, max_turns: None, max_amps: None, context: None }
    }
}

/// What was done.
#[derive(Clone, Debug)]
pub struct Plan {
    pub part: Part,
    pub before: f64,
    pub after: f64,
    /// Every tile added: type, rarity, hex.
    pub placed: Vec<(String, u8, (i32, i32))>,
    /// The stock that was not needed.
    pub left: Vec<StockItem>,
    /// How many whole candidates the simulator judged.
    pub judged: usize,
    /// The hexes of each route that was laid, source to sink.
    pub routes: Vec<Vec<(i32, i32)>>,
}

fn is_sink(goal: Goal, t: &Tile) -> bool {
    match goal {
        // a mount, or a link out to another part (energy handed on to the limb's own mounts)
        Goal::Weapons => {
            matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")
                || (flow::is_link(&t.tile_type) && t.target_slot.is_some_and(|s| s != BodySlot::Torso as u8))
        }
        Goal::Returns => flow::is_link(&t.tile_type) && t.target_slot.is_some(),
    }
}

/// A tile a packet passes straight through (so a route may run over it as it stands).
fn passes_straight(t: &Tile) -> bool {
    let (d, _) = flow::desc_for(t);
    match d.kind {
        0 | 1 | 4 | 18 | 20 => true,
        5 => d.infuse_syn != 0,
        _ => false,
    }
}

/// The score of a part: for weapons the damage per second their packets make (the game's own shot cap included), for a return the energy sent back; a share of it extra if it carries the wanted element, cut hard if the grid never settles
/// and a little if a tile is overloaded (so neither a runaway loop nor a choked tile wins).
pub fn score(part: &Part, o: &Options) -> f64 {
    if let Some(ctx) = &o.context {
        let mut b = ctx.clone();
        if let Some(p) = b.parts.iter_mut().find(|p| p.slot == part.slot) {
            *p = part.clone();
        }
        return build_dps(&b, o.want_elem);
    }
    let (pf, outs) = flow::simulate_part(part, o.incoming.clone());
    let mut s = 0.0;
    for out in &outs {
        let counts = matches!((o.goal, &out.kind), (Goal::Weapons, OutputKind::Weapon) | (Goal::Returns, OutputKind::Link(BodySlot::Torso)));
        if !counts {
            continue;
        }
        let share = o.want_elem.map_or(0.0, |e| out.syn[e as usize] / out.magnitude.max(1e-9));
        let worth = match o.goal {
            Goal::Weapons => {
                // what a weapon makes of it: damage per second, with the game's own cap on a shot, so energy past what a mount can use is worth nothing
                let rarity = part.tiles.iter().find(|t| (t.coord.q, t.coord.r) == out.coord).map_or(0, |t| t.rarity);
                let damage = crate::shots::past_knee(out.magnitude * flow::power_multiplier(rarity, 1) * shot_tuning().damage_per_energy);
                damage / shots::mount_interval(damage)
            }
            Goal::Returns => out.magnitude,
        };
        s += worth * (1.0 + share);
    }
    if pf.saturated {
        s *= 0.25;
    }
    if pf.cells.iter().any(|c| c.overload) {
        s *= 0.7;
    }
    s
}

#[derive(Clone, Debug)]
struct Route {
    /// Hexes entered after the source, in order, ending on the sink (or on the hex that will get a new mount).
    cells: Vec<(i32, i32)>,
    /// Reflector turns: hex and rotation.
    turns: Vec<((i32, i32), u8)>,
    /// Free hexes the route runs over (not turns, not the end) that can hold an amplifier, in the order it first reaches them, with how many times
    /// the packet passes each (a route that bounces off the edge or crosses itself passes a hex twice, and an amplifier there counts twice).
    slots: Vec<((i32, i32), u32)>,
    /// The end is a free hex that gets a new mount.
    new_mount: bool,
}

const INF: u8 = 255;
/// A route may not be longer than this many steps (the simulator gives up at 200).
const MAX_STEPS: usize = 150;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Dec {
    Slot,
    Turn(u8),
}

#[derive(Default)]
struct Walk {
    /// What the route has decided about each free hex it has reached so far; a later pass over the hex obeys it.
    decided: HashMap<(i32, i32), Dec>,
    /// Hexes entered, in order, repeats included.
    cells: Vec<(i32, i32)>,
    /// (hex, heading) states on the current walk: entering one twice is a loop that never ends, so it is cut.
    seen: HashSet<((i32, i32), u8)>,
    turns: Vec<((i32, i32), u8)>,
    slot_order: Vec<(i32, i32)>,
}

struct Search<'a> {
    valid: &'a HashSet<(i32, i32)>,
    tiles: &'a HashMap<(i32, i32), &'a Tile>,
    reserved: &'a HashSet<(i32, i32)>,
    goal: Goal,
    /// Reflectors this search may use right now (it deepens one at a time).
    turn_cap: usize,
    can_place_mount: bool,
    nodes: usize,
    budget: usize,
    found: Vec<Route>,
    /// The fewest new reflectors needed to reach a sink from "about to leave this hex heading this way" (empty when a new mount may go anywhere).
    need: HashMap<((i32, i32), u8), u8>,
    /// Routes carrying at least this many amplifier passes are as good as a route gets; the search stops once it has `keep` of them.
    enough: u32,
    keep: usize,
    good: usize,
}

impl Search<'_> {
    /// What a packet does on entering hex `n`, by the tile that is there now.
    fn step_kind(&self, n: (i32, i32)) -> Step {
        if !self.valid.contains(&n) {
            return Step::Edge;
        }
        if self.reserved.contains(&n) {
            return Step::Blocked;
        }
        match self.tiles.get(&n) {
            Some(t) if is_sink(self.goal, t) => Step::Sink,
            Some(t) if flow::desc_for(t).0.kind == 3 => Step::Reflect(t.rotation),
            Some(t) if passes_straight(t) => Step::Through,
            Some(_) => Step::Blocked,
            None => Step::Free,
        }
    }

    /// Bellman-Ford over (hex, heading): the fewest new reflectors to reach a sink, edge bounces included, so the search never follows a branch that
    /// cannot finish.
    fn compute_need(&mut self) {
        if self.can_place_mount {
            return;
        }
        let mut f: HashMap<((i32, i32), u8), u8> = HashMap::new();
        let cells: Vec<(i32, i32)> = self.valid.iter().copied().collect();
        let get = |f: &HashMap<((i32, i32), u8), u8>, c: (i32, i32), d: u8| f.get(&(c, d)).copied().unwrap_or(INF);
        for _ in 0..96 {
            let mut changed = false;
            for &c in &cells {
                for d in 0..6u8 {
                    let nx = HexCoord::new(c.0, c.1).neighbor(d as usize);
                    let n = (nx.q, nx.r);
                    let v = match self.step_kind(n) {
                        Step::Blocked => INF,
                        Step::Sink => 0,
                        Step::Edge => get(&f, c, (d + 3) % 6),
                        Step::Through => get(&f, n, d),
                        Step::Reflect(rot) => get(&f, n, (d + rot) % 6),
                        Step::Free => {
                            let straight = get(&f, n, d);
                            let turned = [1u8, 5, 2, 4].iter().map(|r| get(&f, n, (d + r) % 6)).min().unwrap_or(INF).saturating_add(1);
                            straight.min(turned)
                        }
                    };
                    if v < get(&f, c, d) {
                        f.insert((c, d), v);
                        changed = true;
                    }
                }
            }
            if !changed {
                break;
            }
        }
        self.need = f;
    }

    fn need_at(&self, c: (i32, i32), d: usize) -> usize {
        if self.can_place_mount {
            0
        } else {
            self.need.get(&(c, d as u8)).copied().unwrap_or(INF) as usize
        }
    }

    fn go(&mut self, from: (i32, i32), dir: usize, w: &mut Walk) {
        self.nodes += 1;
        if self.nodes > self.budget || self.good >= self.keep || w.turns.len() + self.need_at(from, dir) > self.turn_cap || w.cells.len() > MAX_STEPS {
            return;
        }
        if !w.seen.insert((from, dir as u8)) {
            return; // the packet has been here, heading this way, before: it would go round for ever
        }
        let next = HexCoord::new(from.0, from.1).neighbor(dir);
        let n = (next.q, next.r);
        match w.decided.get(&n).copied() {
            // a hex this route has already settled: the packet obeys what is there
            Some(Dec::Slot) => {
                w.cells.push(n);
                self.go(n, dir, w);
                w.cells.pop();
            }
            Some(Dec::Turn(rot)) => {
                w.cells.push(n);
                self.go(n, (dir + rot as usize) % 6, w);
                w.cells.pop();
            }
            None => match self.step_kind(n) {
                Step::Blocked => {}
                Step::Edge => self.go(from, (dir + 3) % 6, w), // it bounces and comes back along the same line
                Step::Sink => {
                    let mut cells = w.cells.clone();
                    cells.push(n);
                    self.record(&Walk { cells, ..Default::default() }, w, false);
                }
                Step::Through => {
                    w.cells.push(n);
                    self.go(n, dir, w);
                    w.cells.pop();
                }
                Step::Reflect(rot) => {
                    // a reflector already on the board turns the packet for free
                    w.cells.push(n);
                    self.go(n, (dir + rot as usize) % 6, w);
                    w.cells.pop();
                }
                Step::Free => {
                    // a free hex: it may take the new mount here, an amplifier on the way on, or a reflector turning the packet
                    if self.can_place_mount {
                        let mut cells = w.cells.clone();
                        cells.push(n);
                        self.record(&Walk { cells, ..Default::default() }, w, true);
                    }
                    w.cells.push(n);
                    w.decided.insert(n, Dec::Slot);
                    w.slot_order.push(n);
                    self.go(n, dir, w);
                    w.slot_order.pop();
                    w.decided.remove(&n);
                    if w.turns.len() < self.turn_cap {
                        for rot in [1u8, 5, 2, 4] {
                            // (3 would send it straight back down its own route)
                            w.decided.insert(n, Dec::Turn(rot));
                            w.turns.push((n, rot));
                            self.go(n, (dir + rot as usize) % 6, w);
                            w.turns.pop();
                            w.decided.remove(&n);
                        }
                    }
                    w.cells.pop();
                }
            },
        }
        w.seen.remove(&(from, dir as u8));
    }

    fn record(&mut self, done: &Walk, w: &Walk, new_mount: bool) {
        let cells = done.cells.clone();
        let slots: Vec<((i32, i32), u32)> = w
            .slot_order
            .iter()
            .map(|c| (*c, cells.iter().filter(|x| *x == c).count() as u32))
            .filter(|(c, k)| *k > 0 && !(new_mount && cells.last() == Some(c)))
            .collect();
        if slots.len() as u32 >= self.enough {
            self.good += 1;
        }
        self.found.push(Route { cells, turns: w.turns.clone(), slots, new_mount });
    }
}

#[derive(Clone, Copy)]
enum Step {
    Blocked,
    Edge,
    Sink,
    Through,
    Reflect(u8),
    Free,
}

/// Take `n` tiles of `tile_type` from the stock, best rarity first (or worst first for `worst_first`), returning their rarities.
fn take(stock: &mut [StockItem], tile_type: &str, n: usize, worst_first: bool) -> Vec<u8> {
    let mut idx: Vec<usize> = (0..stock.len()).filter(|&i| stock[i].tile_type == tile_type && stock[i].count > 0).collect();
    idx.sort_by_key(|&i| if worst_first { stock[i].rarity as i32 } else { -(stock[i].rarity as i32) });
    let mut out = Vec::new();
    for i in idx {
        while stock[i].count > 0 && out.len() < n {
            stock[i].count -= 1;
            out.push(stock[i].rarity);
        }
    }
    out
}

fn count_of(stock: &[StockItem], tile_type: &str) -> usize {
    stock.iter().filter(|s| s.tile_type == tile_type).map(|s| s.count as usize).sum()
}

fn put(part: &mut Part, tile_type: &str, rarity: u8, at: (i32, i32), rotation: u8, syn: Option<u8>, placed: &mut Vec<(String, u8, (i32, i32))>) {
    let mut t = Tile::fresh(tile_type, rarity);
    t.coord = HexCoord::new(at.0, at.1);
    t.rotation = rotation;
    if syn.is_some() {
        t.syn = syn;
    }
    part.tiles.push(t);
    placed.push((tile_type.to_string(), rarity, at));
}

/// One candidate laid onto the part, with the stock it leaves.
fn lay(
    part: &Part,
    stock: &[StockItem],
    route: &Route,
    infusers: usize,
    amp_cap: usize,
    o: &Options,
) -> Option<(Part, Vec<StockItem>, Vec<(String, u8, (i32, i32))>)> {
    let mut p = part.clone();
    let mut left = stock.to_vec();
    let mut placed = Vec::new();
    // reflectors: the cheapest in stock (they only turn the packet)
    let rs = take(&mut left, "Reflector", route.turns.len(), true);
    if rs.len() < route.turns.len() {
        return None;
    }
    for ((at, rot), r) in route.turns.iter().zip(rs) {
        put(&mut p, "Reflector", r, *at, *rot, None, &mut placed);
    }
    if route.new_mount {
        let m = take(&mut left, "Weapon Mount", 1, false);
        let end = *route.cells.last()?;
        put(&mut p, "Weapon Mount", *m.first()?, end, 1, None, &mut placed);
    }
    // infusers first on the route (what they add is then amplified by everything after them), then the best amplifiers
    let mut slots = route.slots.iter().map(|(c, _)| *c);
    if infusers > 0 {
        if let Some(e) = o.want_elem {
            for r in take(&mut left, "Elemental Infuser", infusers, false) {
                let Some(at) = slots.next() else { break };
                put(&mut p, "Elemental Infuser", r, at, 1, Some(e), &mut placed);
            }
        }
    }
    // the hexes the packet crosses most often get the best amplifiers (an amplifier counts once per pass)
    let mut free: Vec<(i32, i32)> = slots.collect();
    let passes = |c: &(i32, i32)| route.slots.iter().find(|(x, _)| x == c).map_or(1, |(_, k)| *k);
    free.sort_by_key(|c| std::cmp::Reverse(passes(c)));
    let amps = take(&mut left, "Amplifier", free.len().min(o.max_amps.unwrap_or(usize::MAX)).min(amp_cap), false);
    for (at, r) in free.into_iter().zip(amps) {
        put(&mut p, "Amplifier", r, at, 1, None, &mut placed);
    }
    Some((p, left, placed))
}

/// Lay the connecting tiles of `part` from `stock` (see the module notes). The part's own tiles are never touched.
pub fn autofill(part: &Part, stock: &[StockItem], o: &Options) -> Plan {
    let before = score(part, o);
    let mut best = part.clone();
    let mut best_score = before;
    let mut left: Vec<StockItem> = stock.to_vec();
    let mut placed_all = Vec::new();
    let mut routes = Vec::new();
    let mut judged = 0usize;
    let valid: HashSet<(i32, i32)> = part.hexes.iter().map(|h| (h.q, h.r)).collect();

    // the energy sources: every face of every reactor, and the entry a peripheral part is fed through (G: east, into the origin)
    let mut sources: Vec<((i32, i32), usize)> = Vec::new();
    for t in part.tiles.iter().filter(|t| flow::is_reactor(&t.tile_type)) {
        let faces: Vec<u8> = if t.faces.is_empty() { vec![0] } else { t.faces.clone() };
        for f in faces {
            sources.push(((t.coord.q, t.coord.r), (f % 6) as usize));
        }
    }
    if !o.incoming.is_empty() {
        // a peripheral part is fed at its origin: an Energy Intake there sends the energy out of its faces; with no intake it flows in from the west
        let intakes: Vec<&Tile> = part.tiles.iter().filter(|t| t.tile_type == "Energy Intake").collect();
        for t in &intakes {
            let faces: Vec<u8> = if t.faces.is_empty() { vec![0] } else { t.faces.clone() };
            for f in faces {
                sources.push(((t.coord.q, t.coord.r), (f % 6) as usize));
            }
        }
        if intakes.is_empty() {
            sources.push(((-1, 0), 0));
        }
    }

    let mut reserved: HashSet<(i32, i32)> = HashSet::new();
    for src in sources {
        let have_sink = best.tiles.iter().any(|t| is_sink(o.goal, t));
        let tiles_now: HashMap<(i32, i32), &Tile> = best.tiles.iter().map(|t| ((t.coord.q, t.coord.r), t)).collect();
        let amps_total = count_of(&left, "Amplifier").min(o.max_amps.unwrap_or(usize::MAX));
        let max_turns = count_of(&left, "Reflector").min(o.max_turns.unwrap_or(usize::MAX));
        let mut search = Search {
            valid: &valid,
            tiles: &tiles_now,
            reserved: &reserved,
            goal: o.goal,
            turn_cap: 0,
            can_place_mount: o.goal == Goal::Weapons && !have_sink && count_of(&left, "Weapon Mount") > 0,
            nodes: 0,
            budget: o.max_nodes,
            found: Vec::new(),
            need: HashMap::new(),
            enough: (amps_total + count_of(&left, "Elemental Infuser").min(4)) as u32,
            keep: o.keep,
            good: 0,
        };
        search.compute_need();
        // deepen one reflector at a time: the fewest-turn routes first, then windier ones, until there are enough good routes or the budget is spent
        let per_level = (o.max_nodes / (max_turns + 1)).max(2_000);
        for cap in 0..=max_turns {
            if search.good >= search.keep || search.need_at(src.0, src.1) > cap {
                continue;
            }
            search.turn_cap = cap;
            search.nodes = 0;
            search.budget = per_level;
            search.go(src.0, src.1, &mut Walk::default());
        }
        let mut found = std::mem::take(&mut search.found);
        drop(search);
        found.sort_by_key(|a| (a.cells.clone(), a.turns.clone()));
        found.dedup_by(|a, b| a.cells == b.cells && a.turns == b.turns);
        // the routes with the most amplifier slots first (capped at what the stock can fill), then fewer turns, then shorter: stable and deterministic
        found.sort_by_key(|r| {
            (-(r.slots.len().min(amps_total) as i64), -(r.slots.iter().map(|(_, k)| *k as i64).sum::<i64>()), r.turns.len(), r.cells.len(), r.cells.clone())
        });
        found.truncate(o.keep);

        // stage 1: every route with all the amplifiers it can take, judged by the simulator
        let mut stage1: Vec<(f64, usize, usize)> = Vec::new();
        let inf_choices = |route: &Route| -> Vec<usize> {
            if o.want_elem.is_some() && count_of(&left, "Elemental Infuser") > 0 {
                vec![0, count_of(&left, "Elemental Infuser").min(route.slots.len()).min(4)]
            } else {
                vec![0]
            }
        };
        for (ri, route) in found.iter().enumerate() {
            for inf in inf_choices(route) {
                let Some((p, _, _)) = lay(&best, &left, route, inf, usize::MAX, o) else { continue };
                judged += 1;
                stage1.push((score(&p, o), ri, inf));
            }
        }
        stage1.sort_by(|a, b| b.0.partial_cmp(&a.0).unwrap_or(std::cmp::Ordering::Equal).then(a.1.cmp(&b.1)).then(a.2.cmp(&b.2)));
        // stage 2: more is not always better (a shot's damage is capped, and too much energy overloads or never settles), so the best few routes are
        // tried with fewer amplifiers too, down to none, and the count the simulator likes best is kept (the same score for fewer tiles wins)
        let mut winner: Option<(Part, Vec<StockItem>, Vec<(String, u8, (i32, i32))>, f64, Route)> = None;
        let better = |a: f64, ta: usize, b: f64, tb: usize| a > b * (1.0 + 1e-9) || (a >= b * (1.0 - 1e-9) && ta < tb);
        for (_, ri, inf) in stage1.iter().take(4) {
            let route = &found[*ri];
            let Some((_, _, placed_all_amps)) = lay(&best, &left, route, *inf, usize::MAX, o) else { continue };
            let n = placed_all_amps.iter().filter(|(t, _, _)| t == "Amplifier").count();
            let mut ladder: Vec<usize> = vec![n, n * 3 / 4, n / 2, n / 3, n / 4, n / 6, n / 8, n / 12, 4, 3, 2, 1, 0].into_iter().filter(|k| *k <= n).collect();
            ladder.sort_unstable_by(|a, b| b.cmp(a));
            ladder.dedup();
            for k in ladder {
                let Some((p, l, placed)) = lay(&best, &left, route, *inf, k, o) else { continue };
                judged += 1;
                let s = score(&p, o);
                // it must beat the part as it stands; among candidates that do, better by more than rounding, or the same for fewer tiles
                if s > best_score * (1.0 + 1e-9) && winner.as_ref().is_none_or(|w| better(s, placed.len(), w.3, w.2.len())) {
                    winner = Some((p, l, placed, s, route.clone()));
                }
            }
        }
        if let Some((p, l, placed, s, route)) = winner {
            best = p;
            left = l;
            best_score = s;
            reserved.extend(route.cells.iter().copied());
            placed_all.extend(placed);
            routes.push(route.cells);
        }
    }
    if best_score < before {
        // cannot happen (a candidate is only taken if it scores higher), but the contract is "never worse": hand the part back untouched
        return Plan { part: part.clone(), before, after: before, placed: Vec::new(), left: stock.to_vec(), judged, routes: Vec::new() };
    }
    left.retain(|s| s.count > 0);
    Plan { part: best, before, after: best_score, placed: placed_all, left, judged, routes }
}

/// The packets a peripheral part is fed, read from the whole build's flow (what the links into `slot` carry).
pub fn incoming_for(flow: &flow::BuildFlow, slot: BodySlot) -> Vec<Packet> {
    flow.outputs
        .iter()
        .filter(|o| o.kind == OutputKind::Link(slot) && o.magnitude > 0.0)
        .map(|o| {
            let mut p = flow::probe_packet(0.0, 0);
            p.syn = [0.0; flow::SYN_NAMES.len()];
            p.syn_present = [false; flow::SYN_NAMES.len()];
            for (k, v) in o.syn.iter().enumerate() {
                if *v > 0.0 {
                    p.add_synergy(k, *v);
                }
            }
            p.set_magnitude(o.magnitude);
            p
        })
        .collect()
}

/// What a part is for: a head or backpack with a way back to the torso and no gun of its own conditions energy and returns it; everything else feeds weapons.
pub fn goal_for(part: &Part) -> Goal {
    let returns = part.tiles.iter().any(|t| is_sink(Goal::Returns, t) && t.target_slot == Some(BodySlot::Torso as u8));
    let guns = part.tiles.iter().any(|t| is_sink(Goal::Weapons, t));
    if matches!(part.slot, BodySlot::Head | BodySlot::Backpack) && returns && !guns {
        Goal::Returns
    } else {
        Goal::Weapons
    }
}

/// Fill one part of a build from the stock, fed what the rest of the build actually sends it.
pub fn fill_slot(build: &Build, slot: BodySlot, stock: &[StockItem], want_elem: Option<u8>) -> Option<Plan> {
    let part = build.part(slot)?;
    let goal = goal_for(part);
    let mut o = Options::new(goal);
    o.want_elem = want_elem;
    o.context = Some(build.clone());
    if slot != BodySlot::Torso {
        let flow = flow::simulate_build(build);
        o.incoming = incoming_for(&flow, slot);
        if o.incoming.is_empty() && !part.tiles.iter().any(|t| flow::is_reactor(&t.tile_type)) {
            return None; // nothing reaches it and it makes nothing: there is nothing to route
        }
    }
    Some(autofill(part, stock, &o))
}

/// What filling a whole build did.
#[derive(Clone, Debug)]
pub struct BuildPlan {
    pub build: Build,
    pub parts: Vec<(BodySlot, Plan)>,
    /// Energy into weapons, before and after.
    pub before: f64,
    pub after: f64,
    pub left: Vec<StockItem>,
}

/// Damage per second the whole build's weapons make from what reaches them (the same worth as a part's, summed), with the same penalties.
fn build_dps(b: &Build, want_elem: Option<u8>) -> f64 {
    let f = flow::simulate_build(b);
    let mut s = 0.0;
    for out in f.outputs.iter().filter(|o| o.kind == OutputKind::Weapon) {
        let rarity = b.part(out.part).and_then(|p| p.tiles.iter().find(|t| (t.coord.q, t.coord.r) == out.coord)).map_or(0, |t| t.rarity);
        let damage = crate::shots::past_knee(out.magnitude * flow::power_multiplier(rarity, 1) * shot_tuning().damage_per_energy);
        let share = want_elem.map_or(0.0, |e| out.syn[e as usize] / out.magnitude.max(1e-9));
        s += damage / shots::mount_interval(damage) * (1.0 + share);
    }
    if f.parts.iter().any(|p| p.saturated) {
        s *= 0.25;
    }
    if f.parts.iter().any(|p| p.cells.iter().any(|c| c.overload)) {
        s *= 0.7;
    }
    // coverage comes first: every weapon mount should be fed. A bot that pours everything into one arm and leaves the other dead is not the better build,
    // however big the one arm's number, so the number of fed mounts decides and the damage only breaks ties between builds that feed as many.
    let mounts = b.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")).count();
    if mounts > 0 {
        let fed = f.outputs.iter().filter(|o| o.kind == OutputKind::Weapon && o.magnitude > 0.0).count().min(mounts);
        s += fed as f64 * COVERAGE_WORTH;
    }
    s
}

/// What one fed weapon mount is worth in the fill's score: far more than any damage figure (a shot is capped, so a mount makes at most a few hundred thousand a second), so coverage always wins, and small enough that the damage still shows in the sum.
const COVERAGE_WORTH: f64 = 1.0e9;

/// The whole bot's score: a billion per fed weapon mount plus its damage per second (the fill's own measure, public for the placement search).
pub fn weapon_dps(b: &Build) -> f64 {
    build_dps(b, None)
}

fn build_score(b: &Build) -> f64 {
    build_dps(b, None)
}

fn reflector_count(plan: &Plan) -> usize {
    plan.placed.iter().filter(|(t, _, _)| t == "Reflector").count()
}

/// Fill every part from one stock, torso first (its guns are what everything is for), then the head and backpack (which condition what goes back to
/// the torso), then the limbs. Two things keep one part from starving another, which is what a greedy order does:
/// 1. **connect first**: a trial pass with only reflectors and mounts finds how many reflectors each part needs just to reach a sink, and the real pass
///    reserves that many for it;
/// 2. **the split is judged, not guessed**: the rest of the reflectors and the amplifiers are shared between the torso and the other parts in several
///    proportions, and the split the simulator scores best for the whole build is kept.
///
/// The whole build is judged again at the end: if the weapons ended up with less energy than before, the build is handed back unchanged.
pub fn fill_build(build: &Build, stock: &[StockItem], want_elem: Option<u8>) -> BuildPlan {
    let before = build_score(build);
    let order = [BodySlot::Torso, BodySlot::Head, BodySlot::Backpack, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg];
    // 1. how many reflectors (and mounts) each part needs to be connected at all
    let bare: Vec<StockItem> = stock.iter().filter(|s| matches!(s.tile_type.as_str(), "Reflector" | "Weapon Mount")).cloned().collect();
    let mut scratch = build.clone();
    let mut need: HashMap<BodySlot, usize> = HashMap::new();
    for slot in order {
        if let Some(plan) = fill_slot(&scratch, slot, &bare, None) {
            need.insert(slot, reflector_count(&plan));
            if let Some(p) = scratch.parts.iter_mut().find(|p| p.slot == slot) {
                *p = plan.part;
            }
        }
    }
    let reflectors = stock.iter().filter(|s| s.tile_type == "Reflector").map(|s| s.count as usize).sum::<usize>();
    let amps = stock.iter().filter(|s| s.tile_type == "Amplifier").map(|s| s.count as usize).sum::<usize>();
    let spare = reflectors.saturating_sub(need.values().sum());
    let others: Vec<BodySlot> = order.iter().copied().filter(|s| *s != BodySlot::Torso && build.part(*s).is_some()).collect();

    let mut best: Option<BuildPlan> = None;
    for share in [1.0f64, 0.7, 0.5, 0.3] {
        let mut b = build.clone();
        let mut left: Vec<StockItem> = stock.to_vec();
        let mut parts = Vec::new();
        for (i, slot) in order.iter().copied().enumerate() {
            let Some(part) = b.part(slot) else { continue };
            let goal = goal_for(part);
            let mut o = Options::new(goal);
            o.want_elem = want_elem;
            o.context = Some(b.clone());
            let n_other = others.len().max(1);
            let (extra_t, extra_a) = if slot == BodySlot::Torso {
                (((spare as f64) * share).round() as usize, ((amps as f64) * share).ceil() as usize)
            } else {
                // the rest is shared evenly; the last part to be filled may take what is left
                let rest_t = ((spare as f64) * (1.0 - share)).round() as usize;
                let rest_a = ((amps as f64) * (1.0 - share)).ceil() as usize;
                let last = i == order.len() - 1 || others.last() == Some(&slot);
                if last {
                    (usize::MAX / 2, usize::MAX / 2)
                } else {
                    (rest_t / n_other + 1, rest_a / n_other + 1)
                }
            };
            o.max_turns = Some(need.get(&slot).copied().unwrap_or(0).saturating_add(extra_t));
            o.max_amps = Some(extra_a);
            if slot != BodySlot::Torso {
                let flow = flow::simulate_build(&b);
                o.incoming = incoming_for(&flow, slot);
                if o.incoming.is_empty() && !part.tiles.iter().any(|t| flow::is_reactor(&t.tile_type)) {
                    continue;
                }
            }
            let plan = autofill(part, &left, &o);
            if plan.placed.is_empty() {
                continue;
            }
            if let Some(p) = b.parts.iter_mut().find(|p| p.slot == slot) {
                *p = plan.part.clone();
            }
            left = plan.left.clone();
            parts.push((slot, plan));
        }
        let after = build_score(&b);
        if best.as_ref().is_none_or(|x| after > x.after * (1.0 + 1e-9)) {
            best = Some(BuildPlan { build: b, parts, before, after, left });
        }
    }
    if let Some(p) = best.as_mut() {
        split_pass(p);
        aim_way_back(p);
    }
    match best {
        Some(p) if p.after >= before => p,
        _ => BuildPlan { build: build.clone(), parts: Vec::new(), before, after: before, left: stock.to_vec() },
    }
}

/// A splitter is worth laying only where it raises the whole bot's firepower by at least this much.
const SPLIT_GAIN: f64 = 1.05;

/// The search above lays one route a part; splitters from the stock go on afterwards, one at a time: each empty hex is
/// tried with every pair and triple of output faces, the best one is kept if it pays (`SPLIT_GAIN`) and makes no new loop.
fn split_pass(plan: &mut BuildPlan) {
    while let Some(k) = plan.left.iter().position(|s| s.tile_type == "Splitter" && s.count > 0) {
        let rarity = plan.left[k].rarity;
        let now = flow::simulate_build(&plan.build);
        let loops = now.loop_loss();
        let mut best: Option<(f64, usize, Tile)> = None;
        for (pi, part) in plan.build.parts.iter().enumerate() {
            for &hex in &part.hexes {
                if part.tile_index_at(hex).is_some() || part.fixed_sinks.contains(&hex) {
                    continue;
                }
                for faces in 0u8..64 {
                    if !(2..=3).contains(&faces.count_ones()) {
                        continue;
                    }
                    let mut t = Tile::fresh("Splitter", rarity);
                    t.coord = hex;
                    t.faces = (0..6).filter(|d| faces & (1 << d) != 0).collect();
                    let mut trial = plan.build.clone();
                    trial.parts[pi].tiles.push(t.clone());
                    let score = build_score(&trial);
                    if score > best.as_ref().map_or(build_score(&plan.build) * SPLIT_GAIN, |b| b.0) && flow::simulate_build(&trial).loop_loss() <= loops {
                        best = Some((score, pi, t));
                    }
                }
            }
        }
        let Some((score, pi, t)) = best else { break };
        let slot = plan.build.parts[pi].slot;
        plan.build.parts[pi].tiles.push(t.clone());
        plan.after = score;
        plan.left[k].count -= 1;
        let part = plan.build.parts[pi].clone();
        match plan.parts.iter_mut().find(|p| p.0 == slot) {
            Some((_, p)) => {
                p.placed.push((t.tile_type.clone(), t.rarity, (t.coord.q, t.coord.r)));
                p.part = part;
            }
            None => plan.parts.push((
                slot,
                Plan {
                    part,
                    placed: vec![(t.tile_type.clone(), t.rarity, (t.coord.q, t.coord.r))],
                    routes: Vec::new(),
                    judged: 0,
                    before: plan.before,
                    after: score,
                    left: plan.left.clone(),
                },
            )),
        }
    }
}

/// Turn the torso's way back to where the laid routes make the most of what the head and backpack send home.
fn aim_way_back(plan: &mut BuildPlan) {
    if !crate::returns::aim(&mut plan.build) {
        return;
    }
    plan.after = build_score(&plan.build);
    if let Some(torso) = plan.build.part(BodySlot::Torso) {
        for (_, p) in plan.parts.iter_mut().filter(|(s, _)| *s == BodySlot::Torso) {
            p.part = torso.clone();
        }
    }
}

/// What a rebuild did.
#[derive(Clone, Debug)]
pub struct Rebuild {
    /// The bot after: the rebuilt layout, or the original if no rebuild beat it.
    pub build: Build,
    /// Energy into weapons (damage per second, as the fill scores it) before and after.
    pub before: f64,
    pub after: f64,
    /// Parts whose tiles changed.
    pub changed: Vec<BodySlot>,
}

/// Tiles a rebuild takes off the bot and lays again: the routing pieces. Reactors, mounts, links, intakes, infusers (they carry a set element) and
/// everything else stay where they are, so a rebuild reroutes the bot, it never redesigns it.
fn is_route_piece(t: &Tile) -> bool {
    !t.is_fixed && matches!(t.tile_type.as_str(), "Reflector" | "Amplifier")
}

/// Lift the routing pieces off `slots` (all parts if empty) and add them to a copy of the stock.
fn lift(build: &Build, slots: &[BodySlot], stock: &[StockItem]) -> (Build, Vec<StockItem>) {
    let mut b = build.clone();
    let mut pool: Vec<StockItem> = stock.to_vec();
    for part in b.parts.iter_mut().filter(|p| slots.is_empty() || slots.contains(&p.slot)) {
        let (lifted, kept): (Vec<Tile>, Vec<Tile>) = part.tiles.drain(..).partition(is_route_piece);
        part.tiles = kept;
        for t in lifted {
            match pool.iter_mut().find(|x| x.tile_type == t.tile_type && x.rarity == t.rarity) {
                Some(x) => x.count += 1,
                None => pool.push(StockItem::new(&t.tile_type, t.rarity, 1)),
            }
        }
    }
    (b, pool)
}

/// Rebuild the routes of one part (`Some(slot)`) or of the whole bot (`None`) from scratch: the routing pieces are lifted off, put back with the haul's
/// stock and laid again by the same search. Because the old pieces no longer stand in the way and are available again, this reaches layouts a
/// fill cannot (a long winding route, a part whose old tiles blocked the better path). The rebuild is judged against the original with the real
/// simulator, and the original is kept if it was as good, so this is never worse than doing nothing. The caller reconciles the haul from the
/// tile counts before and after.
pub fn rebuild(build: &Build, slot: Option<BodySlot>, stock: &[StockItem], want_elem: Option<u8>) -> Rebuild {
    let before = build_score(build);
    let slots: Vec<BodySlot> = slot.into_iter().collect();
    let (lifted, pool) = lift(build, &slots, stock);
    let candidate = match slot {
        Some(s) => match fill_slot(&lifted, s, &pool, want_elem) {
            Some(plan) => {
                let mut b = lifted.clone();
                if let Some(p) = b.parts.iter_mut().find(|p| p.slot == s) {
                    *p = plan.part;
                }
                b
            }
            None => lifted,
        },
        None => fill_build(&lifted, &pool, want_elem).build,
    };
    let after = build_score(&candidate);
    if after > before * (1.0 + 1e-9) {
        let changed = build.parts.iter().filter(|p| candidate.part(p.slot).is_some_and(|c| c.tiles != p.tiles)).map(|p| p.slot).collect();
        Rebuild { build: candidate, before, after, changed }
    } else {
        Rebuild { build: build.clone(), before, after: before, changed: Vec::new() }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn disc(radius: i32) -> Vec<HexCoord> {
        let mut v = Vec::new();
        for q in -radius..=radius {
            for r in -radius..=radius {
                if (q + r).abs() <= radius {
                    v.push(HexCoord::new(q, r));
                }
            }
        }
        v
    }

    fn core_at(q: i32, r: i32, face: u8) -> Tile {
        let mut c = Tile::fresh("Core Reactor", 2);
        c.coord = HexCoord::new(q, r);
        c.faces = vec![face];
        c.is_fixed = true;
        c
    }

    fn mount_at(q: i32, r: i32) -> Tile {
        let mut m = Tile::fresh("Weapon Mount", 1);
        m.coord = HexCoord::new(q, r);
        m
    }

    fn torso(radius: i32, tiles: Vec<Tile>) -> Part {
        Part { slot: BodySlot::Torso, rarity: 2, name: "t".into(), hexes: disc(radius), fixed_sinks: vec![], tiles, blocks: None, grown: None }
    }

    fn stock(amps: u32, reflectors: u32) -> Vec<StockItem> {
        vec![StockItem::new("Amplifier", 1, amps), StockItem::new("Reflector", 0, reflectors)]
    }

    #[test]
    fn a_straight_run_gets_every_free_hex_amplified() {
        let p = torso(4, vec![core_at(-4, 0, 0), mount_at(4, 0)]);
        let plan = autofill(&p, &stock(20, 0), &Options::new(Goal::Weapons));
        assert_eq!(plan.placed.len(), 7, "the seven free hexes between core and mount: {:?}", plan.placed);
        assert!(plan.placed.iter().all(|(t, _, at)| t == "Amplifier" && at.1 == 0));
        assert!(plan.after > plan.before * 4.0, "{} -> {}", plan.before, plan.after);
    }

    #[test]
    fn a_mount_off_the_line_is_reached_by_reflectors_and_the_route_is_made_long_on_purpose() {
        // the core fires east along the middle row; the mount sits in the top corner, so a turn is a must, and with plenty of amplifiers the route winds
        let p = torso(4, vec![core_at(-4, 0, 0), mount_at(0, -4)]);
        let short = autofill(&p, &stock(0, 4), &Options::new(Goal::Weapons));
        assert!(short.after > short.before, "reachable with reflectors alone: {} -> {}", short.before, short.after);
        let plan = autofill(&p, &stock(40, 4), &Options::new(Goal::Weapons));
        let amps = plan.placed.iter().filter(|(t, _, _)| t == "Amplifier").count();
        assert!(plan.after > short.after * 2.0, "amplifiers on the way pay: {} vs {}", plan.after, short.after);
        // no shot is capped, so more amplifiers keep paying; the route is whatever the simulator likes best (it may bounce off the edge)
        assert!(amps >= 3, "{amps} amplifiers on {:?}", plan.routes);
        assert!(plan.after > 2000.0, "the mount's damage is saturated: {}", plan.after);
    }

    #[test]
    fn more_reflectors_in_stock_make_a_longer_better_route() {
        let p = torso(4, vec![core_at(-4, 0, 0), mount_at(-4, 1)]);
        let one = autofill(&p, &stock(60, 1), &Options::new(Goal::Weapons));
        let many = autofill(&p, &stock(60, 6), &Options::new(Goal::Weapons));
        assert!(many.after >= one.after, "never worse with more to use");
        assert!(many.routes[0].len() > 4, "winds: {:?}", many.routes);
    }

    #[test]
    fn a_splitter_in_stock_is_laid_where_it_feeds_a_second_gun() {
        let p = torso(3, vec![core_at(-3, 0, 0), mount_at(3, 0), mount_at(3, -3)]);
        let build = Build { name: "t".into(), parts: vec![p] };
        let s = vec![StockItem::new("Splitter", 1, 1)];
        let without = fill_build(&build, &[], None);
        let with = fill_build(&build, &s, None);
        assert!(with.after > without.after * SPLIT_GAIN, "{} -> {}", without.after, with.after);
        assert!(with.build.parts[0].tiles.iter().any(|t| t.tile_type == "Splitter"));
        assert_eq!(with.left.iter().map(|x| x.count).sum::<u32>(), 0);
    }

    #[test]
    fn it_places_a_mount_when_there_is_none_and_the_stock_has_one() {
        let p = torso(3, vec![core_at(-3, 0, 0)]);
        let mut s = stock(10, 2);
        s.push(StockItem::new("Weapon Mount", 1, 1));
        let plan = autofill(&p, &s, &Options::new(Goal::Weapons));
        assert!(plan.part.tiles.iter().any(|t| t.tile_type == "Weapon Mount"), "{:?}", plan.placed);
        assert!(plan.after > 0.0 && plan.before == 0.0);
    }

    #[test]
    fn it_never_lifts_a_tile_never_leaves_the_part_and_never_spends_more_than_the_stock() {
        let mut blocker = Tile::fresh("Anchor", 0);
        blocker.coord = HexCoord::new(-2, 0);
        let p = torso(4, vec![core_at(-4, 0, 0), mount_at(4, 0), blocker]);
        let s = stock(5, 3);
        let plan = autofill(&p, &s, &Options::new(Goal::Weapons));
        for t in &p.tiles {
            assert!(plan.part.tiles.iter().any(|x| x.coord == t.coord && x.tile_type == t.tile_type), "{} stays", t.tile_type);
        }
        assert!(plan.part.tiles.iter().all(|t| plan.part.hexes.contains(&t.coord)), "on the part");
        let mut seen = HashSet::new();
        assert!(plan.part.tiles.iter().all(|t| seen.insert((t.coord.q, t.coord.r))), "one tile per hex");
        let used = |name: &str| plan.placed.iter().filter(|(t, _, _)| t == name).count();
        assert!(used("Amplifier") <= 5 && used("Reflector") <= 3);
        assert!(plan.after > plan.before, "it went round the blocker");
    }

    #[test]
    fn it_is_deterministic_and_never_worse_than_what_it_was_given() {
        let p = torso(4, vec![core_at(-4, 0, 0), mount_at(0, -4)]);
        let a = autofill(&p, &stock(12, 3), &Options::new(Goal::Weapons));
        let b = autofill(&p, &stock(12, 3), &Options::new(Goal::Weapons));
        assert_eq!(a.part, b.part);
        assert_eq!(a.placed, b.placed);
        // already-built, nothing in stock: handed back unchanged
        let none = autofill(&a.part, &[], &Options::new(Goal::Weapons));
        assert_eq!(none.part, a.part);
        assert!(none.after >= none.before);
        // a part with no way to reach any mount stays as it was
        let walled = torso(2, vec![core_at(-2, 0, 0), mount_at(2, 0)]);
        let w = autofill(&walled, &[], &Options::new(Goal::Weapons));
        assert_eq!(w.part, walled);
    }

    #[test]
    fn a_head_or_backpack_return_is_amplified_and_infused_on_the_way_back_to_the_torso() {
        // the peripheral entry is the origin, flowing east; the return link sits in a far corner
        let mut ret = Tile::fresh("Torso Return", 0);
        ret.coord = HexCoord::new(-1, 3);
        ret.target_slot = Some(BodySlot::Torso as u8);
        let part = Part {
            slot: BodySlot::Backpack,
            rarity: 2,
            name: "pack".into(),
            hexes: disc(3),
            fixed_sinks: vec![HexCoord::new(-1, 3)],
            tiles: vec![ret],
            blocks: None,
            grown: None,
        };
        let mut incoming = flow::probe_packet(100.0, 0); // raw energy: an infuser converts it
        incoming.dir = 0;
        let mut o = Options::new(Goal::Returns);
        o.incoming = vec![incoming];
        let mut s = stock(8, 4);
        s.push(StockItem::new("Elemental Infuser", 2, 2));
        let base = autofill(&part, &[], &o);
        let plan = autofill(&part, &s, &o);
        assert!(plan.after > base.after * 3.0, "returned energy grows with the route: {} -> {}", base.after, plan.after);
        // with a wanted element the infusers join the route and the returned energy carries that element
        o.want_elem = Some(1);
        let fire = autofill(&part, &s, &o);
        assert!(fire.part.tiles.iter().any(|t| t.tile_type == "Elemental Infuser" && t.syn == Some(1)), "{:?}", fire.placed);
        assert!(fire.after >= plan.after);
    }

    #[test]
    fn a_whole_build_is_filled_head_and_backpack_first_and_never_ends_worse() {
        let core = core_at(0, 0, 0);
        let torso = Part {
            slot: BodySlot::Torso,
            rarity: 2,
            name: "t".into(),
            hexes: disc(4),
            fixed_sinks: vec![],
            tiles: vec![core, mount_at(0, -4), {
                let mut l = Tile::fresh("Backpack Link", 0);
                l.coord = HexCoord::new(4, 0);
                l.target_slot = Some(BodySlot::Backpack as u8);
                l.is_fixed = true;
                l
            }],
            blocks: None,
            grown: None,
        };
        let mut ret = Tile::fresh("Torso Return", 0);
        ret.coord = HexCoord::new(-1, 3);
        ret.target_slot = Some(BodySlot::Torso as u8);
        let pack = Part {
            slot: BodySlot::Backpack,
            rarity: 2,
            name: "pack".into(),
            hexes: disc(3),
            fixed_sinks: vec![HexCoord::new(-1, 3)],
            tiles: vec![ret],
            blocks: None,
            grown: None,
        };
        let b = Build { name: "b".into(), parts: vec![torso, pack] };
        assert_eq!(goal_for(&b.parts[1]), Goal::Returns);
        assert_eq!(goal_for(&b.parts[0]), Goal::Weapons);
        let plan = fill_build(&b, &stock(30, 8), None);
        assert!(plan.after >= plan.before, "{} -> {}", plan.before, plan.after);
        assert!(
            plan.parts.iter().any(|(s, _)| *s == BodySlot::Torso),
            "the torso route was laid: {:?} left {:?}",
            plan.parts.iter().map(|(s, p)| (*s, p.placed.len(), p.before, p.after)).collect::<Vec<_>>(),
            plan.left
        );
        let spent: u32 = plan.left.iter().map(|s| s.count).sum();
        assert!(spent < 38, "something was used");
        // the same inputs, the same build; and with no stock nothing changes
        assert_eq!(fill_build(&b, &stock(30, 8), None).build, plan.build);
        assert_eq!(fill_build(&b, &[], None).build, b);
    }

    #[test]
    fn random_parts_and_stocks_never_break_the_rules() {
        let mut seed = 0x2545_F491u64;
        let mut rnd = |n: u64| {
            seed ^= seed << 13;
            seed ^= seed >> 7;
            seed ^= seed << 17;
            seed % n
        };
        for case in 0..120 {
            let radius = 2 + rnd(4) as i32;
            let hexes = disc(radius);
            let mut tiles: Vec<Tile> = Vec::new();
            let mut free: Vec<HexCoord> = hexes.clone();
            let take_hex = |free: &mut Vec<HexCoord>, k: u64| free.remove((k as usize) % free.len());
            let c = take_hex(&mut free, rnd(1000));
            tiles.push(core_at(c.q, c.r, rnd(6) as u8));
            if rnd(4) > 0 {
                let m = take_hex(&mut free, rnd(1000));
                tiles.push(mount_at(m.q, m.r));
            }
            for _ in 0..rnd(4) {
                let b = take_hex(&mut free, rnd(1000));
                let mut t = Tile::fresh(["Anchor", "Amplifier", "Structural Strut", "Reflector"][rnd(4) as usize], rnd(5) as u8);
                t.coord = b;
                t.rotation = rnd(6) as u8;
                tiles.push(t);
            }
            let part = torso(radius, tiles);
            let mut st = vec![
                StockItem::new("Amplifier", rnd(5) as u8, rnd(25) as u32),
                StockItem::new("Amplifier", rnd(5) as u8, rnd(6) as u32),
                StockItem::new("Reflector", rnd(5) as u8, rnd(7) as u32),
            ];
            if rnd(2) == 0 {
                st.push(StockItem::new("Weapon Mount", 1, 1));
            }
            let mut o = Options::new(Goal::Weapons);
            o.max_nodes = 20_000;
            let plan = autofill(&part, &st, &o);
            assert!(plan.after >= plan.before - 1e-9, "case {case}: worse {} -> {}", plan.before, plan.after);
            let mut seen = HashSet::new();
            assert!(
                plan.part.tiles.iter().all(|t| plan.part.hexes.contains(&t.coord) && seen.insert((t.coord.q, t.coord.r))),
                "case {case}: tiles on free hexes of the part"
            );
            for t in &part.tiles {
                assert!(plan.part.tiles.iter().any(|x| x == t), "case {case}: {} untouched", t.tile_type);
            }
            for item in &st {
                let used = plan.placed.iter().filter(|(n, r, _)| *n == item.tile_type && *r == item.rarity).count() as u32;
                let total: u32 = st.iter().filter(|x| x.tile_type == item.tile_type && x.rarity == item.rarity).map(|x| x.count).sum();
                assert!(used <= total, "case {case}: {} r{} used {used} of {total}", item.tile_type, item.rarity);
            }
            assert_eq!(autofill(&part, &st, &o).part, plan.part, "case {case}: deterministic");
        }
    }

    #[test]
    fn a_big_part_with_a_big_stock_is_filled_quickly() {
        let p = torso(6, vec![core_at(-6, 0, 0), mount_at(0, -6)]);
        let t = std::time::Instant::now();
        let plan = autofill(&p, &stock(60, 10), &Options::new(Goal::Weapons));
        let ms = t.elapsed().as_millis();
        // about 1.5 s on the dev laptop when idle; the bound has room for a busy machine (a game running beside the tests made it flaky at 2 s)
        assert!(plan.after > plan.before && ms < 6000, "{ms} ms");
    }

    #[test]
    fn the_stock_starter_with_its_amplifiers_lifted_gets_them_back_where_they_pay() {
        let Ok(mut b) = crate::load::load_build("../../config/builds/starter.json") else { return };
        let before_full = build_score(&b);
        for p in b.parts.iter_mut() {
            p.tiles.retain(|t| t.tile_type != "Amplifier");
        }
        let stripped = build_score(&b);
        let plan = fill_build(&b, &stock(20, 4), None);
        eprintln!(
            "[starter] full {before_full:.0}, stripped {stripped:.0}, refilled {:.0}; {:?}",
            plan.after,
            plan.parts.iter().map(|(s, p)| (*s, p.placed.len())).collect::<Vec<_>>()
        );
        assert!(plan.after > stripped, "amplifiers go back on the routes: {stripped} -> {}", plan.after);
    }

    fn placed(name: &str, rarity: u8, q: i32, r: i32, rot: u8) -> Tile {
        let mut t = Tile::fresh(name, rarity);
        t.coord = HexCoord::new(q, r);
        t.rotation = rot;
        t
    }

    #[test]
    fn a_rebuild_reuses_the_tiles_it_lifts_and_beats_a_badly_routed_part() {
        // the old layout wastes its pieces off the line: the core fires east along the middle row, the mount is in the top corner
        let bad = torso(
            4,
            vec![
                core_at(-4, 0, 0),
                mount_at(0, -4),
                placed("Amplifier", 1, 0, 3, 0),
                placed("Amplifier", 1, 1, 3, 0),
                placed("Reflector", 0, 3, 1, 0),
                placed("Amplifier", 1, 2, 2, 0),
            ],
        );
        let build = Build { name: "t".into(), parts: vec![bad.clone()] };
        let r = rebuild(&build, Some(BodySlot::Torso), &[], None);
        assert!(r.after > r.before, "the same pieces, laid again, make more: {} -> {}", r.before, r.after);
        assert_eq!(r.changed, vec![BodySlot::Torso]);
        let count = |b: &Build, n: &str| b.parts[0].tiles.iter().filter(|t| t.tile_type == n).count();
        assert!(count(&r.build, "Amplifier") <= 3 && count(&r.build, "Reflector") <= 1, "no more than it lifted: it had no stock");
        assert!(
            r.build.parts[0].tiles.iter().any(|t| t.tile_type == "Core Reactor") && r.build.parts[0].tiles.iter().any(|t| t.tile_type == "Weapon Mount"),
            "reactor and mount stay"
        );
        // more stock reaches further than the lifted pieces alone
        let more = rebuild(&build, Some(BodySlot::Torso), &stock(30, 4), None);
        assert!(more.after >= r.after);
    }

    #[test]
    fn a_rebuild_never_makes_a_good_layout_worse_and_is_deterministic() {
        let p = torso(4, vec![core_at(-4, 0, 0), mount_at(4, 0)]);
        let filled = autofill(&p, &stock(20, 0), &Options::new(Goal::Weapons)).part;
        let build = Build { name: "t".into(), parts: vec![filled] };
        let a = rebuild(&build, None, &[], None);
        assert!(a.after >= a.before);
        if a.changed.is_empty() {
            assert_eq!(a.build.parts[0].tiles, build.parts[0].tiles, "unchanged means untouched");
        }
        let b = rebuild(&build, None, &[], None);
        assert_eq!(a.build.parts[0].tiles, b.build.parts[0].tiles);
    }
}
