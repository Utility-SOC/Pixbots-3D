//! Routing puzzles (P3.3): a small part with fixed tiles and a goal ("get this much energy into the mount", "make it fire", "give it two mounts"), a stock of tiles to
//! place, scored on how few you used (par is the solver's best). They run on the real flow simulator, so what a puzzle teaches is what the game does. Puzzles are
//! `config/puzzles/*.json`; `solve` finds the fewest-tiles answer by search, which both sets par and proves every puzzle can be solved.
//!
//! A puzzle file: `{"name", "lesson", "hexes": [[q, r]...], "fixed": [{"type", "q", "r", "rarity", "faces", "rotation", "syn", "charge"}...], "stock": [{"type", "rarity", "count"}...],
//! "goal": {"energy": n, "mounts": n, "element": [syn, share], "charge": n}}`. The part is a torso so its core reactor and mounts behave as they do on a bot.

use crate::flow::{simulate_build, OutputKind};
use crate::model::{BodySlot, Build, Part, Tile};
use pixbots_core::hex::HexCoord;
use serde_json::{json, Value};

/// The most kinds of tile in a puzzle's stock.
pub const MAX_STOCK: usize = 24;
/// The most answers the search tries before it leaves the puzzle to the rules: a mod's puzzle must not keep the game waiting.
const MAX_TRIES: u32 = 200_000;

#[derive(Clone, Debug, PartialEq)]
pub struct Goal {
    /// Energy that must reach weapon mounts in all.
    pub energy: f64,
    /// How many mounts must be fed.
    pub mounts: usize,
    /// An element (synergy index) that must be at least this share of what a mount gets.
    pub element: Option<(usize, f64)>,
    /// A mount must fire with at least this charge multiplier (accumulators).
    pub charge: u16,
}

#[derive(Clone, Debug, PartialEq)]
pub struct StockLine {
    pub tile_type: String,
    pub rarity: u8,
    pub count: u32,
}

#[derive(Clone, Debug)]
pub struct Puzzle {
    pub name: String,
    pub lesson: String,
    pub start: Part,
    pub stock: Vec<StockLine>,
    pub goal: Goal,
    /// The reactor's faces are yours to set (the Mythic-faces lesson): the solver faces every direction a mount lies straight along.
    pub faces_free: bool,
}

/// How a try did.
#[derive(Clone, Debug, PartialEq)]
pub struct Verdict {
    pub solved: bool,
    pub energy: f64,
    pub mounts: usize,
    /// Tiles placed beyond the fixed ones.
    pub tiles_used: usize,
    pub problems: Vec<String>,
}

fn build_of(part: &Part) -> Build {
    Build { name: "puzzle".into(), parts: vec![part.clone()] }
}

fn tile_from(v: &Value) -> Result<Tile, String> {
    let ty = v.get("type").and_then(|t| t.as_str()).ok_or("a tile has no type")?;
    let mut t = Tile::fresh(ty, v.get("rarity").and_then(|r| r.as_u64()).unwrap_or(0).min(4) as u8);
    t.coord = HexCoord::new(
        v.get("q").and_then(|x| x.as_i64()).ok_or("a tile has no q")? as i32,
        v.get("r").and_then(|x| x.as_i64()).ok_or("a tile has no r")? as i32,
    );
    if let Some(f) = v.get("faces").and_then(|f| f.as_array()) {
        t.faces = f.iter().filter_map(|x| x.as_u64()).map(|x| (x % 6) as u8).collect();
    }
    if let Some(r) = v.get("rotation").and_then(|r| r.as_u64()) {
        t.rotation = (r % 6) as u8;
    }
    if let Some(s) = v.get("syn").and_then(|s| s.as_u64()) {
        t.syn = Some(s as u8);
    }
    if let Some(c) = v.get("charge").and_then(|c| c.as_u64()) {
        t.charge = c as u16;
    }
    Ok(t)
}

impl Puzzle {
    pub fn parse(text: &str) -> Result<Puzzle, String> {
        let v: Value = serde_json::from_str(text).map_err(|e| format!("puzzle json: {e}"))?;
        let name = v.get("name").and_then(|n| n.as_str()).ok_or("a puzzle needs a name")?.to_string();
        let hexes: Vec<HexCoord> = v
            .get("hexes")
            .and_then(|h| h.as_array())
            .ok_or("a puzzle needs \"hexes\"")?
            .iter()
            .filter_map(|p| Some(HexCoord::new(p.get(0)?.as_i64()? as i32, p.get(1)?.as_i64()? as i32)))
            .collect();
        if hexes.is_empty() || hexes.len() > 80 {
            return Err("a puzzle has 1 to 80 hexes".into());
        }
        if hexes.iter().any(|h| h.q.unsigned_abs() > 80 || h.r.unsigned_abs() > 80) {
            return Err("a hex is too far from the middle (at most 80 steps)".into());
        }
        let mut tiles = Vec::new();
        for f in v.get("fixed").and_then(|f| f.as_array()).ok_or("a puzzle needs \"fixed\" tiles")? {
            let mut t = tile_from(f)?;
            // a tile may be marked "editable": it starts on the field but the player may turn it, set its faces, or lift it (the Mythic-faces lesson)
            t.is_fixed = !f.get("editable").and_then(|e| e.as_bool()).unwrap_or(false);
            if !hexes.contains(&t.coord) {
                return Err(format!("the fixed {} is off the field", t.tile_type));
            }
            tiles.push(t);
        }
        let stock: Vec<StockLine> = v
            .get("stock")
            .and_then(|s| s.as_array())
            .ok_or("a puzzle needs a \"stock\"")?
            .iter()
            .filter_map(|s| {
                Some(StockLine {
                    tile_type: s.get("type")?.as_str()?.to_string(),
                    rarity: s.get("rarity").and_then(|r| r.as_u64()).unwrap_or(0).min(4) as u8,
                    count: s.get("count")?.as_u64()? as u32,
                })
            })
            .collect();
        if tiles.len() > 80 || stock.len() > MAX_STOCK {
            return Err(format!("at most 80 fixed tiles and {MAX_STOCK} kinds of tile in the stock"));
        }
        let g = v.get("goal").ok_or("a puzzle needs a \"goal\"")?;
        let element = g.get("element").and_then(|e| e.as_array()).and_then(|e| Some((e.first()?.as_u64()? as usize, e.get(1)?.as_f64()?)));
        if element.is_some_and(|(e, _)| e > 10) {
            return Err("the goal's element must be 0 to 10".into());
        }
        let goal = Goal {
            energy: g.get("energy").and_then(|e| e.as_f64()).unwrap_or(0.0),
            mounts: g.get("mounts").and_then(|m| m.as_u64()).unwrap_or(1) as usize,
            element,
            charge: g.get("charge").and_then(|c| c.as_u64()).unwrap_or(1) as u16,
        };
        let start = Part { slot: BodySlot::Torso, rarity: 0, name: name.clone(), hexes, fixed_sinks: Vec::new(), tiles, blocks: None, grown: None };
        Ok(Puzzle {
            name,
            lesson: v.get("lesson").and_then(|l| l.as_str()).unwrap_or("").to_string(),
            start,
            stock,
            goal,
            faces_free: v.get("faces_free").and_then(|f| f.as_bool()).unwrap_or(false),
        })
    }

    pub fn to_json(&self) -> Value {
        json!({"name": self.name, "lesson": self.lesson})
    }

    /// How a part (the start plus what was placed) does against the goal.
    pub fn judge(&self, part: &Part) -> Verdict {
        let b = build_of(part);
        let f = simulate_build(&b);
        let mounts: Vec<&crate::flow::Output> = f.outputs.iter().filter(|o| o.kind == OutputKind::Weapon && o.magnitude > 0.0).collect();
        let energy: f64 = mounts.iter().map(|o| o.magnitude).sum();
        let mut problems = Vec::new();
        if energy + 1e-6 < self.goal.energy {
            problems.push(format!("{:.1} energy reaches the mounts, {:.1} is needed", energy, self.goal.energy));
        }
        if mounts.len() < self.goal.mounts {
            problems.push(format!("{} of {} mounts are fed", mounts.len(), self.goal.mounts));
        }
        if let Some((syn, share)) = self.goal.element {
            let best = mounts.iter().map(|o| if o.syn.iter().sum::<f64>() > 0.0 { o.syn[syn] / o.syn.iter().sum::<f64>() } else { 0.0 }).fold(0.0, f64::max);
            if best + 1e-6 < share {
                problems.push(format!("only {:.0}% of the best packet is the right element, {:.0}% is needed", best * 100.0, share * 100.0));
            }
        }
        if self.goal.charge > 1 {
            let c = part.tiles.iter().filter(|t| t.tile_type == "Weapon Mount").map(|t| crate::shots::effective_charge(part, t)).max().unwrap_or(1);
            if c < self.goal.charge {
                problems.push(format!("the mounts fire with a charge of {c}, {} is needed", self.goal.charge));
            }
        }
        Verdict {
            solved: problems.is_empty(),
            energy,
            mounts: mounts.len(),
            tiles_used: part.tiles.iter().filter(|t| !t.is_fixed && !self.start.tiles.iter().any(|s| s.tile_type == t.tile_type && s.coord == t.coord)).count(),
            problems,
        }
    }

    /// Whether `part` is a legal try: only the stock's tiles beyond the fixed ones, on free hexes of the field.
    pub fn legal(&self, part: &Part) -> Result<(), String> {
        let mut left: Vec<(String, u8, u32)> = self.stock.iter().map(|s| (s.tile_type.clone(), s.rarity, s.count)).collect();
        for t in part.tiles.iter().filter(|t| !t.is_fixed && !self.start.tiles.iter().any(|s| s.tile_type == t.tile_type && s.coord == t.coord)) {
            if !part.hexes.contains(&t.coord) {
                return Err(format!("{} is off the field", t.tile_type));
            }
            match left.iter_mut().find(|l| l.0 == t.tile_type && l.1 == t.rarity && l.2 > 0) {
                Some(l) => l.2 -= 1,
                None => return Err(format!("no {} left in the stock", t.tile_type)),
            }
        }
        let mut seen = std::collections::HashSet::new();
        for t in &part.tiles {
            if !seen.insert((t.coord.q, t.coord.r)) {
                return Err("two tiles on one hex".into());
            }
        }
        Ok(())
    }

    /// A good answer by **rules**, not by exhaustive search (so it stays fast on the harder puzzles, and need not be the best):
    /// 1. if the reactor's faces are free, face every direction in which a mount lies straight along the line;
    /// 2. let the player's own auto-fill lay the route (reflectors at the turns, the best amplifiers on the way, infusers first so what they add is amplified) from the stock;
    /// 3. take away every tile that was not needed, one at a time, while the puzzle stays solved.
    ///
    /// `None` if the rules do not find a solution.
    pub fn solve_by_rules(&self) -> Option<Part> {
        let mut base = self.start.clone();
        if self.goal.charge > 1 {
            for t in base.tiles.iter_mut().filter(|t| t.tile_type == "Weapon Mount") {
                t.charge = self.goal.charge;
            }
        }
        if self.faces_free {
            let mounts: Vec<HexCoord> = base.tiles.iter().filter(|t| t.tile_type == "Weapon Mount").map(|t| t.coord).collect();
            if let Some(core) = base.tiles.iter_mut().find(|t| t.tile_type == "Core Reactor") {
                let cap = crate::flow::max_faces("Core Reactor", core.rarity).max(1);
                let mut faces: Vec<u8> = Vec::new();
                for d in 0..6u8 {
                    let on_ray = mounts.iter().any(|m| (1..8).any(|k| (0..k).fold(core.coord, |c, _| c.neighbor(d as usize)) == *m));
                    if on_ray && faces.len() < cap {
                        faces.push(d);
                    }
                }
                if !faces.is_empty() {
                    core.faces = faces;
                }
            }
        }
        if self.judge(&base).solved {
            return Some(base);
        }
        let stock: Vec<crate::autofill::StockItem> = self.stock.iter().map(|s| crate::autofill::StockItem::new(&s.tile_type, s.rarity, s.count)).collect();
        let mut o = crate::autofill::Options::new(crate::autofill::Goal::Weapons);
        o.want_elem = self.goal.element.map(|e| e.0 as u8);
        let plan = crate::autofill::autofill(&base, &stock, &o);
        let mut part = plan.part;
        // the auto-fill may leave a mount's charge as it found it; make sure the puzzle's own settings stand
        if self.goal.charge > 1 {
            for t in part.tiles.iter_mut().filter(|t| t.tile_type == "Weapon Mount") {
                t.charge = self.goal.charge;
            }
        }
        if !self.judge(&part).solved || self.legal(&part).is_err() {
            return None;
        }
        // take out whatever was not needed
        let mut i = 0;
        while i < part.tiles.len() {
            if part.tiles[i].is_fixed || self.start.tiles.iter().any(|s| s.tile_type == part.tiles[i].tile_type && s.coord == part.tiles[i].coord) {
                i += 1;
                continue;
            }
            let mut trial = part.clone();
            trial.tiles.remove(i);
            if self.judge(&trial).solved {
                part = trial;
            } else {
                i += 1;
            }
        }
        Some(part)
    }

    /// A good answer: the exhaustive search for up to three tiles, else the rules. This is par ("a good answer", not always the best).
    pub fn best_answer(&self) -> Option<Part> {
        // the exhaustive search is only worth it on a small field (it grows with hexes x turns); on a big one the rules answer at once
        if self.start.hexes.len() <= 40 {
            self.solve(3).or_else(|| self.solve_by_rules())
        } else {
            self.solve_by_rules()
        }
    }

    /// The fewest tiles that solve it, by search (every way of placing up to `max_tiles` stock tiles on free hexes, each turned or faced every useful way). `None`
    /// if nothing within the limit does. This is par.
    pub fn solve(&self, max_tiles: usize) -> Option<Part> {
        let free: Vec<HexCoord> = self.start.hexes.iter().copied().filter(|h| !self.start.tiles.iter().any(|t| t.coord == *h)).collect();
        // every (stock line, hex, variant) a tile may be placed as
        let mut options: Vec<(usize, Tile)> = Vec::new();
        for (si, s) in self.stock.iter().enumerate() {
            for h in &free {
                let variants: Vec<Tile> = match s.tile_type.as_str() {
                    "Reflector" | "Directional Conduit" => (0..6u8)
                        .map(|r| {
                            let mut t = Tile::fresh(&s.tile_type, s.rarity);
                            t.rotation = r;
                            t
                        })
                        .collect(),
                    "Splitter" => {
                        let mut v = Vec::new();
                        for mask in 1u8..64 {
                            let faces: Vec<u8> = (0..6u8).filter(|d| mask >> d & 1 == 1).collect();
                            if faces.len() == 2 || faces.len() == 3 {
                                let mut t = Tile::fresh("Splitter", s.rarity);
                                t.faces = faces;
                                v.push(t);
                            }
                        }
                        v
                    }
                    "Elemental Infuser" => {
                        let mut t = Tile::fresh(&s.tile_type, s.rarity);
                        t.syn = Some(self.goal.element.map_or(1, |e| e.0 as u8));
                        vec![t]
                    }
                    "Accumulator" => {
                        let mut t = Tile::fresh(&s.tile_type, s.rarity);
                        t.charge = self.goal.charge.max(2);
                        vec![t]
                    }
                    _ => vec![Tile::fresh(&s.tile_type, s.rarity)],
                };
                for mut t in variants {
                    t.coord = *h;
                    options.push((si, t));
                }
            }
        }
        // a mount may need its charge set when the goal asks for it
        let mut base = self.start.clone();
        if self.goal.charge > 1 {
            for t in base.tiles.iter_mut().filter(|t| t.tile_type == "Weapon Mount") {
                t.charge = self.goal.charge;
            }
        }
        if self.judge(&base).solved {
            return Some(base);
        }
        let mut tries = MAX_TRIES;
        for k in 1..=max_tiles {
            let mut best: Option<Part> = None;
            let mut used = vec![0u32; self.stock.len()];
            let mut chosen: Vec<usize> = Vec::new();
            self.dfs(&options, 0, k, &base, &mut chosen, &mut used, &mut best, &mut tries);
            if best.is_some() {
                return best;
            }
        }
        None
    }

    #[allow(clippy::too_many_arguments)]
    fn dfs(
        &self,
        options: &[(usize, Tile)],
        from: usize,
        left: usize,
        base: &Part,
        chosen: &mut Vec<usize>,
        used: &mut Vec<u32>,
        best: &mut Option<Part>,
        tries: &mut u32,
    ) {
        if best.is_some() || *tries == 0 {
            return;
        }
        if left == 0 {
            *tries -= 1;
            let mut p = base.clone();
            for i in chosen.iter() {
                p.tiles.push(options[*i].1.clone());
            }
            if self.judge(&p).solved {
                *best = Some(p);
            }
            return;
        }
        for i in from..options.len() {
            let (si, t) = &options[i];
            if used[*si] >= self.stock[*si].count || chosen.iter().any(|c| options[*c].1.coord == t.coord) {
                continue;
            }
            used[*si] += 1;
            chosen.push(i);
            self.dfs(options, i + 1, left - 1, base, chosen, used, best, tries);
            chosen.pop();
            used[*si] -= 1;
            if best.is_some() || *tries == 0 {
                return;
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const STRAIGHT: &str = r#"{"name":"Straight","lesson":"an amplifier on the line makes the packet bigger","hexes":[[-1,0],[0,0],[1,0],[2,0],[3,0],[4,0]],
        "fixed":[{"type":"Core Reactor","q":0,"r":0,"faces":[0]},{"type":"Weapon Mount","q":4,"r":0}],
        "stock":[{"type":"Amplifier","count":3}],"goal":{"energy":17,"mounts":1}}"#;

    #[test]
    fn an_unsolved_puzzle_fails_with_reasons_and_the_solver_finds_the_fewest_tiles() {
        let p = Puzzle::parse(STRAIGHT).unwrap();
        let v = p.judge(&p.start);
        assert!(!v.solved && v.tiles_used == 0 && v.problems[0].contains("needed"), "{v:?}");
        let sol = p.solve(3).expect("solvable");
        let v = p.judge(&sol);
        assert!(v.solved, "{v:?}");
        assert_eq!(v.tiles_used, 3, "all three amplifiers are needed for 17");
        assert!(p.legal(&sol).is_ok());
        assert!(p.solve(2).is_none(), "two are not enough");
    }

    #[test]
    fn an_illegal_try_is_refused() {
        let p = Puzzle::parse(STRAIGHT).unwrap();
        let mut cheat = p.start.clone();
        for q in 1..=3 {
            let mut t = Tile::fresh("Amplifier", 4);
            t.coord = HexCoord::new(q, 0);
            cheat.tiles.push(t);
        }
        assert!(p.legal(&cheat).unwrap_err().contains("stock"), "Mythic amplifiers are not in the stock");
        let mut off = p.start.clone();
        let mut t = Tile::fresh("Amplifier", 0);
        t.coord = HexCoord::new(9, 9);
        off.tiles.push(t);
        assert!(p.legal(&off).unwrap_err().contains("off the field"));
        assert!(Puzzle::parse("{}").is_err());
    }

    /// Every shipped puzzle (`config/puzzles/*.json`) parses, fails untouched, and has a solution within its stock.
    #[test]
    fn every_shipped_puzzle_is_solvable_and_not_already_solved() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/puzzles");
        let mut files: Vec<_> = std::fs::read_dir(dir).unwrap().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).collect();
        files.sort();
        assert!(files.len() >= 5, "the first lessons are there");
        for f in files {
            let p = Puzzle::parse(&std::fs::read_to_string(&f).unwrap()).unwrap_or_else(|e| panic!("{}: {e}", f.display()));
            assert!(!p.judge(&p.start).solved, "{}: solved before a tile is placed", p.name);
            let sol = p.best_answer().unwrap_or_else(|| panic!("{}: neither the search nor the rules found a solution", p.name));
            assert!(p.legal(&sol).is_ok() && p.judge(&sol).solved, "{}", p.name);
            println!("puzzle {}: par {}", p.name, p.judge(&sol).tiles_used);
        }
    }
}
