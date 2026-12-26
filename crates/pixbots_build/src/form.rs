//! `Form`: a player-editable voxel shape (a greeble, fairing, bodykit part, or a piece of terrain art), stored compactly so that editing,
//! saving, sharing and drawing stay cheap however wild the creation gets (design in `docs/FORMS.md`).
//!
//! * **Storage:** a small colour palette (at most 32 entries) plus sparse 16-cube chunks; each chunk is run-length encoded along x as
//!   (run length, palette index) pairs with index 0 meaning empty. A boxy 15-cube block is about 160 bytes; a 16-aligned solid chunk is a handful.
//! * **Wire format:** versioned bytes (`encode` / `decode`), varint numbers, hard limits on everything, and a decoder that returns an
//!   error (never panics, never allocates unbounded memory) for truncated or hostile input, so a shared part cannot crash a client.
//! * **Editing:** `set`, `clear`, `fill_box`; an `Edit` list gives undo and redo, and a Scrap cost counts cells added (clearing is free).
//! * **Drawing:** `mesh()` merges coplanar faces of the same colour (greedy meshing), so a smooth fairing costs few triangles; the number
//!   of triangles is the performance budget (`MAX_TRIANGLES`), not the number of cubes.

use crate::mesh::Vertex;
use std::collections::BTreeMap;

pub const VERSION: u8 = 1;
pub const CHUNK: i32 = 16;
pub const MAX_PALETTE: usize = 32;
/// Coordinates are limited to this half range, so a form is at most 128 cubes across.
pub const MAX_COORD: i32 = 63;
/// Most cubes a single form may hold (a budget the sculpting tool enforces).
pub const MAX_CELLS: usize = 6_000;
/// Most triangles a form may draw after merging faces.
pub const MAX_TRIANGLES: usize = 2_500;
/// Most chunks in one form (bounds the work a decoder can be asked to do).
const MAX_CHUNKS: usize = 512;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Form {
    pub palette: Vec<[u8; 3]>,
    /// chunk coordinate -> 16x16x16 palette indices (0 = empty), x fastest then z then y.
    chunks: BTreeMap<(i32, i32, i32), Vec<u8>>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Edit {
    pub at: [i32; 3],
    /// Palette index before and after (0 = empty).
    pub before: u8,
    pub after: u8,
}

#[derive(Debug, PartialEq, Eq)]
pub enum FormError {
    Truncated,
    BadVersion(u8),
    TooBig(&'static str),
    BadIndex,
    BadRun,
}

impl Default for Form {
    fn default() -> Self {
        Form::new()
    }
}

fn split(v: i32) -> (i32, usize) {
    (v.div_euclid(CHUNK), v.rem_euclid(CHUNK) as usize)
}

fn slot(lx: usize, ly: usize, lz: usize) -> usize {
    (ly * CHUNK as usize + lz) * CHUNK as usize + lx
}

impl Form {
    pub fn new() -> Form {
        Form { palette: Vec::new(), chunks: BTreeMap::new() }
    }

    /// Palette index (1-based, so 0 can mean empty) for a colour, adding it if there is room.
    pub fn colour_index(&mut self, c: [u8; 3]) -> Option<u8> {
        if let Some(i) = self.palette.iter().position(|p| *p == c) {
            return Some(i as u8 + 1);
        }
        if self.palette.len() >= MAX_PALETTE {
            return None;
        }
        self.palette.push(c);
        Some(self.palette.len() as u8)
    }

    pub fn get(&self, p: [i32; 3]) -> u8 {
        let ((cx, lx), (cy, ly), (cz, lz)) = (split(p[0]), split(p[1]), split(p[2]));
        self.chunks.get(&(cx, cy, cz)).map_or(0, |c| c[slot(lx, ly, lz)])
    }

    fn put(&mut self, p: [i32; 3], idx: u8) {
        let ((cx, lx), (cy, ly), (cz, lz)) = (split(p[0]), split(p[1]), split(p[2]));
        if idx == 0 {
            if let Some(c) = self.chunks.get_mut(&(cx, cy, cz)) {
                c[slot(lx, ly, lz)] = 0;
                if c.iter().all(|v| *v == 0) {
                    self.chunks.remove(&(cx, cy, cz));
                }
            }
        } else {
            self.chunks.entry((cx, cy, cz)).or_insert_with(|| vec![0u8; (CHUNK * CHUNK * CHUNK) as usize])[slot(lx, ly, lz)] = idx;
        }
    }

    pub fn cell_count(&self) -> usize {
        self.chunks.values().map(|c| c.iter().filter(|v| **v != 0).count()).sum()
    }

    /// Every filled cube: (position, palette index), in a stable order.
    pub fn cells(&self) -> Vec<([i32; 3], u8)> {
        let mut out = Vec::new();
        for (&(cx, cy, cz), c) in &self.chunks {
            for ly in 0..CHUNK as usize {
                for lz in 0..CHUNK as usize {
                    for lx in 0..CHUNK as usize {
                        let v = c[slot(lx, ly, lz)];
                        if v != 0 {
                            out.push(([cx * CHUNK + lx as i32, cy * CHUNK + ly as i32, cz * CHUNK + lz as i32], v));
                        }
                    }
                }
            }
        }
        out
    }

    /// Set one cube. Refuses (returns None) outside the coordinate range, past the cell budget, or with an unknown palette index.
    /// Returns the edit for undo.
    pub fn set(&mut self, p: [i32; 3], idx: u8) -> Option<Edit> {
        if p.iter().any(|c| c.abs() > MAX_COORD) || idx as usize > self.palette.len() {
            return None;
        }
        let before = self.get(p);
        if before == idx {
            return Some(Edit { at: p, before, after: idx });
        }
        if before == 0 && self.cell_count() >= MAX_CELLS {
            return None;
        }
        self.put(p, idx);
        Some(Edit { at: p, before, after: idx })
    }

    pub fn clear(&mut self, p: [i32; 3]) -> Option<Edit> {
        self.set(p, 0)
    }

    /// Fill (or with 0, carve) a box, stopping early at the budget. Returns the edits made.
    pub fn fill_box(&mut self, lo: [i32; 3], hi: [i32; 3], idx: u8) -> Vec<Edit> {
        let mut out = Vec::new();
        for y in lo[1]..=hi[1] {
            for z in lo[2]..=hi[2] {
                for x in lo[0]..=hi[0] {
                    match self.set([x, y, z], idx) {
                        Some(e) if e.before != e.after => out.push(e),
                        Some(_) => {}
                        None => return out,
                    }
                }
            }
        }
        out
    }

    pub fn undo(&mut self, edits: &[Edit]) {
        for e in edits.iter().rev() {
            self.put(e.at, e.before);
        }
    }

    pub fn redo(&mut self, edits: &[Edit]) {
        for e in edits {
            self.put(e.at, e.after);
        }
    }

    /// Scrap for a set of edits: one per cube added or recoloured, nothing for clearing (so players can freely carve).
    pub fn scrap_cost(edits: &[Edit]) -> u32 {
        edits.iter().filter(|e| e.after != 0 && e.before != e.after).count() as u32
    }

    pub fn bounds(&self) -> Option<([i32; 3], [i32; 3])> {
        let cells = self.cells();
        let first = cells.first()?.0;
        let (mut lo, mut hi) = (first, first);
        for (p, _) in &cells {
            for k in 0..3 {
                lo[k] = lo[k].min(p[k]);
                hi[k] = hi[k].max(p[k]);
            }
        }
        Some((lo, hi))
    }

    // ---- wire format ------------------------------------------------------------------------------------------------------

    pub fn encode(&self) -> Vec<u8> {
        let mut out = vec![VERSION];
        put_var(&mut out, self.palette.len() as u32);
        for c in &self.palette {
            out.extend_from_slice(c);
        }
        put_var(&mut out, self.chunks.len() as u32);
        for (&(cx, cy, cz), c) in &self.chunks {
            for v in [cx, cy, cz] {
                put_var(&mut out, zigzag(v));
            }
            // a chunk is 256 rows of 16 cubes along x. Identical neighbouring rows are stored once with a repeat count, and each row is
            // run-length encoded: (repeat, runs, then (run, index) pairs). A solid or boxy chunk is a handful of bytes.
            let rows: Vec<&[u8]> = c.chunks(CHUNK as usize).collect();
            let mut groups: Vec<(u32, &[u8])> = Vec::new();
            for r in rows {
                match groups.last_mut() {
                    Some((n, last)) if *last == r => *n += 1,
                    _ => groups.push((1, r)),
                }
            }
            put_var(&mut out, groups.len() as u32);
            for (n, row) in groups {
                put_var(&mut out, n);
                let mut runs: Vec<(u32, u8)> = Vec::new();
                for &v in row {
                    match runs.last_mut() {
                        Some((k, last)) if *last == v => *k += 1,
                        _ => runs.push((1, v)),
                    }
                }
                put_var(&mut out, runs.len() as u32);
                for (k, v) in runs {
                    put_var(&mut out, k);
                    out.push(v);
                }
            }
        }
        out
    }

    pub fn decode(b: &[u8]) -> Result<Form, FormError> {
        let mut r = Reader { b, i: 0 };
        let v = r.byte()?;
        if v != VERSION {
            return Err(FormError::BadVersion(v));
        }
        let np = r.var()? as usize;
        if np > MAX_PALETTE {
            return Err(FormError::TooBig("palette"));
        }
        let mut f = Form::new();
        for _ in 0..np {
            f.palette.push([r.byte()?, r.byte()?, r.byte()?]);
        }
        let nc = r.var()? as usize;
        if nc > MAX_CHUNKS {
            return Err(FormError::TooBig("chunks"));
        }
        let mut cells = 0usize;
        for _ in 0..nc {
            let key = (unzig(r.var()?), unzig(r.var()?), unzig(r.var()?));
            if [key.0, key.1, key.2].iter().any(|k| k.abs() > MAX_COORD / CHUNK + 1) {
                return Err(FormError::TooBig("coordinate"));
            }
            let ng = r.var()? as usize;
            if ng > (CHUNK * CHUNK) as usize {
                return Err(FormError::BadRun);
            }
            let mut chunk = Vec::with_capacity((CHUNK * CHUNK * CHUNK) as usize);
            for _ in 0..ng {
                let repeat = r.var()? as usize;
                let nruns = r.var()? as usize;
                if repeat == 0
                    || repeat > (CHUNK * CHUNK) as usize
                    || nruns == 0
                    || nruns > CHUNK as usize
                    || chunk.len() / CHUNK as usize + repeat > (CHUNK * CHUNK) as usize
                {
                    return Err(FormError::BadRun);
                }
                let mut row: Vec<u8> = Vec::with_capacity(CHUNK as usize);
                for _ in 0..nruns {
                    let n = r.var()? as usize;
                    let idx = r.byte()?;
                    if idx as usize > np {
                        return Err(FormError::BadIndex);
                    }
                    if n == 0 || row.len() + n > CHUNK as usize {
                        return Err(FormError::BadRun);
                    }
                    row.extend(std::iter::repeat(idx).take(n));
                }
                if row.len() != CHUNK as usize {
                    return Err(FormError::BadRun);
                }
                cells += repeat * row.iter().filter(|v| **v != 0).count();
                if cells > MAX_CELLS {
                    return Err(FormError::TooBig("cells"));
                }
                for _ in 0..repeat {
                    chunk.extend_from_slice(&row);
                }
            }
            if chunk.len() != (CHUNK * CHUNK * CHUNK) as usize {
                return Err(FormError::BadRun);
            }
            if chunk.iter().any(|v| *v != 0) {
                f.chunks.insert(key, chunk);
            }
        }
        Ok(f)
    }

    // ---- drawing ----------------------------------------------------------------------------------------------------------

    /// Triangles with merged coplanar faces of one colour. One cube is 1 unit; `unit` scales it (metres per cube).
    pub fn mesh(&self, unit: f32) -> Vec<Vertex> {
        let Some((lo, hi)) = self.bounds() else { return Vec::new() };
        let mut out = Vec::new();
        let dims = [(hi[0] - lo[0] + 1) as usize, (hi[1] - lo[1] + 1) as usize, (hi[2] - lo[2] + 1) as usize];
        let at = |p: [i32; 3]| self.get(p);
        for axis in 0..3usize {
            let (u, v) = ((axis + 1) % 3, (axis + 2) % 3);
            for dir in [-1i32, 1] {
                for layer in 0..dims[axis] as i32 {
                    // the mask of visible faces on this layer: palette index or 0
                    let mut mask = vec![0u8; dims[u] * dims[v]];
                    for j in 0..dims[v] {
                        for i in 0..dims[u] {
                            let mut p = [0i32; 3];
                            p[axis] = lo[axis] + layer;
                            p[u] = lo[u] + i as i32;
                            p[v] = lo[v] + j as i32;
                            let here = at(p);
                            let mut q = p;
                            q[axis] += dir;
                            if here != 0 && at(q) == 0 {
                                mask[j * dims[u] + i] = here;
                            }
                        }
                    }
                    // greedy merge: grow a run along u, then down v
                    for j in 0..dims[v] {
                        let mut i = 0;
                        while i < dims[u] {
                            let c = mask[j * dims[u] + i];
                            if c == 0 {
                                i += 1;
                                continue;
                            }
                            let mut w = 1;
                            while i + w < dims[u] && mask[j * dims[u] + i + w] == c {
                                w += 1;
                            }
                            let mut h = 1;
                            'grow: while j + h < dims[v] {
                                for k in 0..w {
                                    if mask[(j + h) * dims[u] + i + k] != c {
                                        break 'grow;
                                    }
                                }
                                h += 1;
                            }
                            for jj in 0..h {
                                for ii in 0..w {
                                    mask[(j + jj) * dims[u] + i + ii] = 0;
                                }
                            }
                            let col = self.palette[(c - 1) as usize];
                            let colf = [col[0] as f32 / 255.0, col[1] as f32 / 255.0, col[2] as f32 / 255.0];
                            // the quad's corners
                            let face = (lo[axis] + layer + if dir > 0 { 1 } else { 0 }) as f32;
                            let (u0, v0) = ((lo[u] + i as i32) as f32, (lo[v] + j as i32) as f32);
                            let mk = |du: f32, dv: f32| {
                                let mut p = [0.0f32; 3];
                                p[axis] = face * unit;
                                p[u] = (u0 + du) * unit;
                                p[v] = (v0 + dv) * unit;
                                p
                            };
                            let mut n = [0.0f32; 3];
                            n[axis] = dir as f32;
                            let corners = [mk(0.0, 0.0), mk(w as f32, 0.0), mk(w as f32, h as f32), mk(0.0, h as f32)];
                            // wind so the front faces along the normal: (u, v, axis) is a right-handed frame when axis+1, axis+2 cycle
                            let order: [usize; 6] = if dir > 0 { [0, 1, 2, 0, 2, 3] } else { [0, 2, 1, 0, 3, 2] };
                            for k in order {
                                out.push(Vertex { pos: corners[k], normal: n, color: colf });
                            }
                            i += w;
                        }
                    }
                }
            }
        }
        out
    }

    /// Whether the form fits the drawing and cube budgets.
    pub fn within_budget(&self) -> bool {
        self.cell_count() <= MAX_CELLS && self.mesh(1.0).len() / 3 <= MAX_TRIANGLES
    }
}

fn zigzag(v: i32) -> u32 {
    ((v << 1) ^ (v >> 31)) as u32
}

fn unzig(v: u32) -> i32 {
    ((v >> 1) as i32) ^ -((v & 1) as i32)
}

fn put_var(out: &mut Vec<u8>, mut v: u32) {
    while v >= 0x80 {
        out.push((v as u8 & 0x7f) | 0x80);
        v >>= 7;
    }
    out.push(v as u8);
}

struct Reader<'a> {
    b: &'a [u8],
    i: usize,
}

impl Reader<'_> {
    fn byte(&mut self) -> Result<u8, FormError> {
        let v = *self.b.get(self.i).ok_or(FormError::Truncated)?;
        self.i += 1;
        Ok(v)
    }
    fn var(&mut self) -> Result<u32, FormError> {
        let (mut v, mut shift) = (0u32, 0u32);
        loop {
            let b = self.byte()?;
            if shift >= 32 {
                return Err(FormError::TooBig("number"));
            }
            v |= ((b & 0x7f) as u32) << shift;
            if b & 0x80 == 0 {
                return Ok(v);
            }
            shift += 7;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn block(n: i32) -> Form {
        let mut f = Form::new();
        let c = f.colour_index([200, 60, 40]).unwrap();
        f.fill_box([0, 0, 0], [n - 1, n - 1, n - 1], c);
        f
    }

    fn rng(seed: &mut u64) -> u32 {
        *seed = seed.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
        (*seed >> 33) as u32
    }

    #[test]
    fn a_solid_block_is_tiny_on_the_wire_and_merges_to_twelve_triangles() {
        let f = block(15);
        assert_eq!(f.cell_count(), 3375);
        let bytes = f.encode();
        assert!(bytes.len() < 250, "{} bytes", bytes.len());
        assert_eq!(f.mesh(1.0).len() / 3, 12, "six merged quads");
    }

    #[test]
    fn edits_undo_redo_and_cost_scrap_only_for_what_is_added() {
        let mut f = Form::new();
        let a = f.colour_index([10, 20, 30]).unwrap();
        let b = f.colour_index([200, 200, 10]).unwrap();
        let e = f.fill_box([0, 0, 0], [2, 2, 2], a);
        assert_eq!(e.len(), 27);
        assert_eq!(Form::scrap_cost(&e), 27);
        let snap = f.clone();
        let carve = f.fill_box([1, 1, 1], [1, 1, 1], 0);
        assert_eq!(Form::scrap_cost(&carve), 0, "carving is free");
        assert_eq!(f.cell_count(), 26);
        let paint = f.fill_box([0, 0, 0], [0, 0, 2], b);
        assert_eq!(Form::scrap_cost(&paint), 3, "repainting costs per cube");
        f.undo(&paint);
        f.undo(&carve);
        assert_eq!(f, snap);
        f.redo(&carve);
        assert_eq!(f.cell_count(), 26);
        assert!(f.set([0, 0, 0], 9).is_none(), "unknown colour");
        assert!(f.set([MAX_COORD + 1, 0, 0], a).is_none(), "out of range");
    }

    #[test]
    fn the_cell_budget_is_enforced() {
        let mut f = Form::new();
        let a = f.colour_index([1, 2, 3]).unwrap();
        let e = f.fill_box([0, 0, 0], [30, 30, 30], a);
        assert_eq!(e.len(), MAX_CELLS);
        assert_eq!(f.cell_count(), MAX_CELLS);
        assert!(f.set([-1, 0, 0], a).is_none());
        assert!(f.set([0, 0, 0], a).is_some(), "recolouring an existing cube is still fine");
    }

    #[test]
    fn random_forms_round_trip_exactly_and_deterministically() {
        let mut seed = 42u64;
        for _ in 0..40 {
            let mut f = Form::new();
            for _ in 0..(rng(&mut seed) % 5 + 1) {
                f.colour_index([(rng(&mut seed) % 256) as u8, (rng(&mut seed) % 256) as u8, (rng(&mut seed) % 256) as u8]);
            }
            for _ in 0..(rng(&mut seed) % 400) {
                let p = [(rng(&mut seed) % 70) as i32 - 35, (rng(&mut seed) % 70) as i32 - 35, (rng(&mut seed) % 70) as i32 - 35];
                let idx = (rng(&mut seed) % (f.palette.len() as u32 + 1)) as u8;
                f.set(p, idx);
            }
            let bytes = f.encode();
            let back = Form::decode(&bytes).expect("decodes");
            assert_eq!(back, f);
            assert_eq!(back.encode(), bytes, "encoding is canonical");
        }
    }

    #[test]
    fn hostile_input_is_an_error_never_a_panic_or_a_huge_allocation() {
        let good = block(6).encode();
        // every truncation fails cleanly
        for n in 0..good.len() {
            assert!(Form::decode(&good[..n]).is_err(), "prefix {n}");
        }
        // random bytes and random corruptions of a good encoding
        let mut seed = 7u64;
        for _ in 0..3000 {
            let mut b = good.clone();
            for _ in 0..(rng(&mut seed) % 4 + 1) {
                let i = rng(&mut seed) as usize % b.len();
                b[i] = rng(&mut seed) as u8;
            }
            let _ = Form::decode(&b); // must return, either way
            let junk: Vec<u8> = (0..(rng(&mut seed) % 64)).map(|_| rng(&mut seed) as u8).collect();
            let _ = Form::decode(&junk);
        }
        assert_eq!(Form::decode(&[9, 0, 0]), Err(FormError::BadVersion(9)));
        // a claim of four billion chunks is rejected up front
        let mut evil = vec![VERSION, 0];
        put_var(&mut evil, u32::MAX);
        assert_eq!(Form::decode(&evil), Err(FormError::TooBig("chunks")));
    }

    #[test]
    fn greedy_meshing_beats_naive_faces_and_stays_closed() {
        // a plus-shaped fairing with a hole: merged faces are far fewer than 6 per cube, and every quad's normal points away from the solid
        let mut f = Form::new();
        let a = f.colour_index([90, 120, 200]).unwrap();
        f.fill_box([0, 0, 0], [9, 2, 9], a);
        f.fill_box([4, 0, 4], [5, 2, 5], 0);
        let tris = f.mesh(1.0).len() / 3;
        assert!(tris < f.cell_count() * 12 / 6, "{tris} triangles for {} cubes", f.cell_count());
        for t in f.mesh(1.0).chunks(3) {
            let (a, b, c) = (t[0].pos, t[1].pos, t[2].pos);
            let n = t[0].normal;
            let cross = [
                (b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]),
                (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
                (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]),
            ];
            assert!(cross[0] * n[0] + cross[1] * n[1] + cross[2] * n[2] > 0.0, "a triangle faces the wrong way");
        }
        assert!(f.within_budget());
        // total surface area equals the exact area of the shape (merging loses nothing)
        let area: f32 = f
            .mesh(1.0)
            .chunks(3)
            .map(|t| {
                let (a, b, c) = (t[0].pos, t[1].pos, t[2].pos);
                let cr = [
                    (b[1] - a[1]) * (c[2] - a[2]) - (b[2] - a[2]) * (c[1] - a[1]),
                    (b[2] - a[2]) * (c[0] - a[0]) - (b[0] - a[0]) * (c[2] - a[2]),
                    (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]),
                ];
                0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt()
            })
            .sum();
        let mut exact = 0.0;
        for (p, _) in f.cells() {
            for axis in 0..3 {
                for d in [-1, 1] {
                    let mut q = p;
                    q[axis] += d;
                    if f.get(q) == 0 {
                        exact += 1.0;
                    }
                }
            }
        }
        assert!((area - exact).abs() < 1e-3, "area {area} vs exact {exact}");
    }

    #[test]
    fn empty_and_negative_coordinates_work() {
        let mut f = Form::new();
        assert!(f.mesh(1.0).is_empty() && f.bounds().is_none() && f.cell_count() == 0);
        let a = f.colour_index([1, 1, 1]).unwrap();
        f.set([-17, -1, -33], a);
        assert_eq!(f.get([-17, -1, -33]), a);
        assert_eq!(f.bounds(), Some(([-17, -1, -33], [-17, -1, -33])));
        assert_eq!(Form::decode(&f.encode()).unwrap(), f);
        f.clear([-17, -1, -33]);
        assert_eq!(f.cell_count(), 0);
        assert_eq!(f.encode().len(), 6, "an emptied form is its header and its one palette colour");
    }
}
