//! Models for the terrain pieces (see `pixbots_sim::recipes::ART`). Every model is built from boxes and frustums to fit the piece's real
//! footprint and height, so a recipe can stretch one. A thin coloured base mark codes the mechanical class at a glance: cover = yellow,
//! rough = tan, hazard = glowing orange, nest = glowing violet, destructible = teal. Colour channels above 1.0 glow (scenery kind 4).

use crate::scenery::Mesh;
use pixbots_sim::recipes::art;
use pixbots_sim::terrain::{Class, Piece, ART_RUBBLE};

type V3 = [f32; 3];

fn mul(c: V3, k: f32) -> V3 {
    [c[0] * k, c[1] * k, c[2] * k]
}

fn hash(p: &Piece, k: u32) -> f32 {
    let mut h = ((p.centre[0] * 13.0) as i32 as u32).wrapping_mul(0x9E37_79B1)
        ^ ((p.centre[2] * 7.0) as i32 as u32).wrapping_mul(0x85EB_CA77)
        ^ k.wrapping_mul(0xC2B2_AE3D);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    ((h ^ (h >> 12)) % 1000) as f32 / 1000.0
}

/// A box standing on the ground: centre x/z, base height y0, full width/height/depth.
fn bx(m: &mut Mesh, c: [f32; 2], y0: f32, s: V3, col: V3) {
    m.cuboid([c[0], y0 + s[1] * 0.5, c[1]], s, col);
}

fn mark(m: &mut Mesh, p: &Piece) {
    let col = match p.class {
        Class::Cover => [0.95, 0.80, 0.15],
        Class::Rough => [0.62, 0.52, 0.34],
        Class::Hazard => [1.9, 0.75, 0.15],
        Class::Spawner => [1.1, 0.45, 1.7],
        Class::Destructible => [0.25, 0.80, 0.78],
        Class::Blocker | Class::Water => return,
    };
    let (x, z, hx, hz) = (p.centre[0], p.centre[2], p.half[0], p.half[2]);
    let t = 0.8;
    bx(m, [x, z - hz - t * 0.5], 0.0, [hx * 2.0 + 2.0 * t, 0.25, t], col);
    bx(m, [x, z + hz + t * 0.5], 0.0, [hx * 2.0 + 2.0 * t, 0.25, t], col);
    bx(m, [x - hx - t * 0.5, z], 0.0, [t, 0.25, hz * 2.0], col);
    bx(m, [x + hx + t * 0.5, z], 0.0, [t, 0.25, hz * 2.0], col);
}

pub fn build(pieces: &[Piece]) -> Mesh {
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    for p in pieces {
        if p.class == Class::Water {
            water(&mut m, p, pieces);
            continue;
        }
        model(&mut m, p);
        mark(&mut m, p);
    }
    m
}

/// A tile of deep water (the Coast tables): a dark sea a little above the table, lighter wave crests on it, and white surf along every edge
/// that meets land (an edge against another water tile stays open, so the tiles read as one sea).
fn water(m: &mut Mesh, p: &Piece, pieces: &[Piece]) {
    let (x, z, hx, hz) = (p.centre[0], p.centre[2], p.half[0], p.half[2]);
    let deep = [0.08, 0.26, 0.44];
    bx(m, [x, z], 0.0, [hx * 2.0, 0.7, hz * 2.0], deep);
    for k in 0..7 {
        let (fx, fz) = (hash(p, k) - 0.5, hash(p, k + 40) - 0.5);
        let len = hx * (0.25 + hash(p, k + 9) * 0.35);
        bx(m, [x + fx * hx * 1.5, z + fz * hz * 1.6], 0.7, [len, 0.12, 1.2], [0.30, 0.55, 0.74]);
    }
    let water_at = |wx: f32, wz: f32| pieces.iter().any(|o| o.class == Class::Water && o.covers(wx, wz, 0.0));
    let surf = [0.93, 0.96, 0.98];
    let t = 2.2;
    for (dx, dz) in [(0.0f32, -1.0f32), (0.0, 1.0), (-1.0, 0.0), (1.0, 0.0)] {
        let probe = [x + dx * (hx + 3.0), z + dz * (hz + 3.0)];
        if water_at(probe[0], probe[1]) {
            continue;
        }
        if dz != 0.0 {
            bx(m, [x, z + dz * (hz - t * 0.5)], 0.7, [hx * 2.0, 0.18, t], surf);
            bx(m, [x, z + dz * (hz + 2.5)], 0.0, [hx * 2.0, 0.12, 5.0], [0.86, 0.78, 0.58]);
        // the wet sand
        } else {
            bx(m, [x + dx * (hx - t * 0.5), z], 0.7, [t, 0.18, hz * 2.0], surf);
            bx(m, [x + dx * (hx + 2.5), z], 0.0, [5.0, 0.12, hz * 2.0], [0.86, 0.78, 0.58]);
        }
    }
}

/// A palm tree: a leaning trunk of segments and a crown of fronds.
fn palm(m: &mut Mesh, at: [f32; 2], h: f32, lean: f32) {
    let segs = 6;
    let tilt = (lean - 0.5) * 0.5;
    for k in 0..segs {
        let y0 = k as f32 * h * 0.85 / segs as f32;
        let off = tilt * y0 * 0.35;
        let w = 1.6 - k as f32 * 0.12;
        m.frustum(
            [at[0] + off, y0, at[1]],
            [w, w],
            [w * 0.9, w * 0.9],
            h * 0.85 / segs as f32,
            k as f32 * 0.3,
            mul([0.50, 0.36, 0.22], 0.85 + 0.05 * (k % 2) as f32),
        );
    }
    let top = [at[0] + tilt * h * 0.85 * 0.35, h * 0.85, at[1]];
    for k in 0..7 {
        let a = k as f32 * std::f32::consts::TAU / 7.0 + lean;
        let (dx, dz) = (a.cos(), a.sin());
        m.cuboid_yaw([top[0] + dx * 4.5, top[1] - 0.8, top[2] + dz * 4.5], [9.0, 0.5, 2.2], -a, [0.20, 0.55, 0.22]);
    }
    m.cuboid(top, [2.4, 2.0, 2.4], [0.35, 0.28, 0.15]); // coconuts
}

fn model(m: &mut Mesh, p: &Piece) {
    let (x, z) = (p.centre[0], p.centre[2]);
    let (hx, hy, hz) = (p.half[0], p.half[1] * 2.0 / 2.0 * 1.0, p.half[2]);
    let h = p.half[1] * 2.0; // full height
    let c = [x, z];
    let stone = [0.60, 0.58, 0.56];
    let dark = [0.22, 0.22, 0.26];
    let _ = hy;
    match p.art {
        0 => bx(m, c, 0.0, [hx * 2.0, h, hz * 2.0], [0.55, 0.57, 0.62]),
        // the Mythic arena: pieces can sit on others (a tier on a roof), so each starts from its own base
        art::ARENA_BLOCK | art::ARENA_TIER => {
            let y0 = p.centre[1] - p.half[1];
            let wall = if p.art == art::ARENA_BLOCK { [0.30, 0.32, 0.40] } else { [0.36, 0.30, 0.46] };
            bx(m, c, y0, [hx * 2.0, h - 0.6, hz * 2.0], wall);
            // the roof: a pad with a lit rim, so it reads as somewhere to stand
            bx(m, c, y0 + h - 0.6, [hx * 2.0, 0.6, hz * 2.0], [0.20, 0.21, 0.26]);
            for (dx, dz, sx, sz) in [(0.0, hz, hx * 2.0, 0.8), (0.0, -hz, hx * 2.0, 0.8), (hx, 0.0, 0.8, hz * 2.0), (-hx, 0.0, 0.8, hz * 2.0)] {
                bx(m, [x + dx, z + dz], y0 + h - 0.2, [sx, 0.6, sz], crate::scenery::glow([0.55, 0.30, 1.0]));
            }
            // windows: lit bands round the walls
            let bands = ((h / 5.0) as i32).max(1);
            for k in 0..bands {
                let y = y0 + 2.0 + k as f32 * 5.0;
                bx(m, [x, z + hz + 0.15], y, [hx * 1.6, 1.4, 0.3], crate::scenery::glow([0.95, 0.80, 0.45]));
                bx(m, [x, z - hz - 0.15], y, [hx * 1.6, 1.4, 0.3], crate::scenery::glow([0.95, 0.80, 0.45]));
            }
        }
        art::ARENA_STEP => {
            let y0 = p.centre[1] - p.half[1];
            bx(m, c, y0, [hx * 2.0, h - 0.4, hz * 2.0], [0.42, 0.42, 0.48]);
            bx(m, c, y0 + h - 0.4, [hx * 2.0, 0.4, hz * 2.0], [0.62, 0.60, 0.66]);
            // a pale tread
        }
        art::MAZE_WALL => {
            bx(m, c, 0.0, [hx * 2.0, h, hz * 2.0], [0.14, 0.15, 0.20]);
            // a neon strip along each face, at bot height, and a capping line
            let (sx, sz) = if hx > hz { (hx * 2.0, hz * 2.0 + 0.3) } else { (hx * 2.0 + 0.3, hz * 2.0) };
            bx(m, c, 9.0, [sx, 0.8, sz], crate::scenery::glow([0.30, 0.85, 1.0]));
            bx(m, c, h - 0.4, [sx, 0.4, sz], crate::scenery::glow([0.55, 0.30, 1.0]));
        }
        art::ARENA_SHIELD => {
            // a heavy shield wall: a thick slab on a footing, with a lit visor slit
            bx(m, c, 0.0, [hx * 2.0 + 2.0, 1.2, hz * 2.0 + 2.0], dark);
            bx(m, c, 1.2, [hx * 2.0, h - 1.2, hz * 2.0], [0.48, 0.50, 0.56]);
            let (sx, sz) = if hx > hz { (hx * 1.6, hz * 2.0 + 0.3) } else { (hx * 2.0 + 0.3, hz * 1.6) };
            bx(m, c, h * 0.7, [sx, 0.9, sz], crate::scenery::glow([1.0, 0.45, 0.20]));
        }
        ART_RUBBLE => {
            bx(m, c, 0.0, [hx * 2.0, 0.6, hz * 2.0], [0.42, 0.40, 0.38]);
            for k in 0..7 {
                let (fx, fz) = (hash(p, k) - 0.5, hash(p, k + 20) - 0.5);
                bx(
                    m,
                    [x + fx * hx * 1.7, z + fz * hz * 1.7],
                    0.3,
                    [2.0 + hash(p, k + 40) * 3.0, 0.5 + hash(p, k + 50) * 0.7, 2.0 + hash(p, k + 60) * 3.0], // (low enough to step over)
                    mul(stone, 0.7 + hash(p, k) * 0.4),
                );
            }
        }
        art::CRATES => {
            for (i, (dx, dz, lvl)) in [(-0.5, -0.4, 0), (0.5, -0.3, 0), (0.0, 0.5, 0), (-0.45, -0.4, 1), (0.1, 0.5, 1)].iter().enumerate() {
                let s = hx * 0.85;
                bx(m, [x + dx * hx, z + dz * hz], *lvl as f32 * s, [s, s, s], [0.78 - i as f32 * 0.05, 0.56, 0.30]);
            }
        }
        art::BARRICADE | art::JERSEY | art::SANDBAGS => {
            let col = if p.art == art::SANDBAGS {
                [0.74, 0.66, 0.45]
            } else if p.art == art::JERSEY {
                [0.72, 0.72, 0.70]
            } else {
                [0.62, 0.34, 0.24]
            };
            bx(m, c, 0.0, [hx * 2.0, h, hz * 2.0], col);
            let n = (hx / 3.0) as i32;
            for k in 0..n.max(2) {
                let fx = -hx + (k as f32 + 0.5) * (2.0 * hx / n.max(2) as f32);
                bx(m, [x + fx, z], h, [hx * 0.7 / n.max(2) as f32 * 2.0, h * 0.25, hz * 2.1], if k % 2 == 0 { [0.95, 0.80, 0.15] } else { [0.15, 0.15, 0.18] });
            }
        }
        art::RUBBLE_FIELD | art::MUD | art::SAND_DRIFT | art::GRAVES => {
            let col = match p.art {
                art::MUD => [0.35, 0.26, 0.17],
                art::SAND_DRIFT => [0.88, 0.76, 0.50],
                art::GRAVES => [0.30, 0.38, 0.28],
                _ => [0.45, 0.43, 0.41],
            };
            bx(m, c, 0.0, [hx * 2.0, 0.5, hz * 2.0], col);
            for k in 0..8 {
                let (fx, fz) = (hash(p, k) - 0.5, hash(p, k + 30) - 0.5);
                let big = if p.art == art::GRAVES {
                    [1.0, 0.7 + hash(p, k + 9) * 0.4, 0.4] // small stones, stepped over
                } else {
                    [2.0 + hash(p, k + 9) * 3.0, 0.5 + hash(p, k + 5) * 0.6, 2.0 + hash(p, k + 7) * 3.0]
                };
                bx(m, [x + fx * hx * 1.7, z + fz * hz * 1.7], 0.4, big, mul(col, 0.8 + hash(p, k + 3) * 0.5));
            }
        }
        art::OIL_POOL | art::LAVA | art::SHALLOWS | art::GEYSER | art::THORNS => {
            let (col, glow) = match p.art {
                art::OIL_POOL => ([0.05, 0.05, 0.08], [0.25, 0.20, 0.40]),
                art::LAVA => ([1.9, 0.55, 0.10], [1.5, 0.80, 0.20]),
                art::SHALLOWS => ([0.25, 0.45, 0.60], [0.45, 0.65, 0.80]),
                art::GEYSER => ([0.42, 0.38, 0.34], [0.95, 0.95, 1.0]),
                _ => ([0.26, 0.18, 0.12], [0.50, 0.15, 0.12]),
            };
            bx(m, c, 0.0, [hx * 2.0, 0.5, hz * 2.0], col);
            for k in 0..if p.art == art::THORNS { 18 } else { 6 } {
                let (fx, fz) = (hash(p, k) - 0.5, hash(p, k + 30) - 0.5);
                // (thorns are many and low: a bot steps over them, and pays for it)
                let s = if p.art == art::THORNS { [0.5, 0.6 + hash(p, k + 3) * 0.5, 0.5] } else { [hx * 0.4, 0.2, hz * 0.3] };
                bx(m, [x + fx * hx * 1.5, z + fz * hz * 1.5], 0.4, s, glow);
            }
            if p.art == art::GEYSER {
                bx(m, c, 0.5, [3.0, 9.0, 3.0], [0.9, 0.92, 0.95]);
            }
        }
        art::DICE_TOWER => {
            bx(m, c, 0.0, [hx * 2.0, h, hz * 2.0], [0.55, 0.12, 0.16]);
            bx(m, c, h, [hx * 2.2, 1.5, hz * 2.2], [0.9, 0.85, 0.7]);
            for lvl in 0..3 {
                bx(m, [x, z + hz + 0.1], 3.0 + lvl as f32 * 4.5, [hx * 1.2, 1.4, 0.4], dark);
            }
            for (dx, dz) in [(-0.4, 0.4), (0.4, -0.4), (0.0, 0.0)] {
                bx(m, [x + dx * hx, z + hz + 0.2], h * 0.55 + dz * 4.0, [1.4, 1.4, 0.4], [0.97, 0.97, 0.95]);
            }
        }
        art::HAYSTACK => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.35, hz * 0.35], h, 0.0, [0.88, 0.76, 0.30]);
            m.frustum([x, h * 0.55, z], [hx * 0.7, hz * 0.7], [0.0, 0.0], h * 0.55, 0.4, [0.80, 0.66, 0.24]);
        }
        art::BARN => {
            bx(m, c, 0.0, [hx * 2.0, h * 0.62, hz * 2.0], [0.62, 0.20, 0.18]);
            m.frustum([x, h * 0.62, z], [hx, hz], [hx * 0.05, hz], h * 0.38, 0.0, [0.28, 0.20, 0.18]);
            bx(m, [x, z + hz + 0.2], 0.0, [hx * 0.5, h * 0.45, 0.5], [0.90, 0.88, 0.82]);
            bx(m, [x, z + hz + 0.3], h * 0.15, [hx * 0.45, 1.0, 0.4], [0.90, 0.88, 0.82]);
        }
        art::HEDGE | art::REEDS => {
            let col = if p.art == art::HEDGE { [0.18, 0.42, 0.18] } else { [0.52, 0.60, 0.28] };
            for k in 0..((hx / 1.5) as i32).max(4) {
                let fx = -hx + (k as f32 + 0.5) * hx * 2.0 / (((hx / 1.5) as i32).max(4) as f32);
                bx(
                    m,
                    [x + fx, z + (hash(p, k as u32) - 0.5) * hz],
                    0.0,
                    [2.2, h * (0.7 + hash(p, k as u32 + 9) * 0.5), hz * 1.4],
                    mul(col, 0.8 + hash(p, k as u32 + 4) * 0.4),
                );
            }
            if p.art == art::HEDGE {
                bx(m, c, h * 0.8, [hx * 1.9, 0.5, hz * 0.6], [0.85, 0.35, 0.50]);
            }
        }
        art::WINDMILL => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.6, hz * 0.6], h * 0.75, 0.0, [0.88, 0.86, 0.80]);
            m.frustum([x, h * 0.75, z], [hx * 0.8, hz * 0.8], [0.0, 0.0], h * 0.25, 0.0, [0.55, 0.22, 0.18]);
            for k in 0..4 {
                let a = k as f32 * std::f32::consts::FRAC_PI_2 + 0.3;
                m.cuboid_yaw([x + a.cos() * 8.0, h * 0.72 + a.sin() * 8.0, z + hz + 1.5], [14.0, 2.0, 0.6], a, [0.92, 0.90, 0.84]);
            }
        }
        art::CONTAINERS => {
            let cols = [[0.75, 0.25, 0.20], [0.20, 0.45, 0.70], [0.88, 0.70, 0.18], [0.25, 0.55, 0.40]];
            let lvl = (h / 6.0).max(1.0) as i32;
            for k in 0..lvl.max(1) {
                bx(m, [x + (hash(p, k as u32) - 0.5) * 2.0, z], k as f32 * 6.0, [hx * 2.0, 5.8, hz * 2.0], cols[((hash(p, 3 + k as u32) * 4.0) as usize) % 4]);
            }
        }
        art::COOLING_TOWER => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.62, hz * 0.62], h * 0.7, 0.0, [0.74, 0.74, 0.72]);
            m.frustum([x, h * 0.7, z], [hx * 0.62, hz * 0.62], [hx * 0.78, hz * 0.78], h * 0.3, 0.0, [0.70, 0.70, 0.68]);
            bx(m, c, h * 0.99, [hx * 1.0, 0.8, hz * 1.0], [0.85, 0.90, 0.95]);
        }
        art::FUEL_TANK => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.9, hz * 0.9], h, 0.0, [0.78, 0.18, 0.16]);
            bx(m, c, h * 0.4, [hx * 2.1, 1.2, hz * 2.1], [0.95, 0.92, 0.85]);
            m.frustum([x, h, z], [hx * 0.9, hz * 0.9], [hx * 0.3, hz * 0.3], 2.0, 0.0, [0.65, 0.15, 0.14]);
        }
        art::COLUMN => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.8, hz * 0.8], h * 0.85, 0.0, stone);
            bx(m, c, h * 0.85, [hx * 2.4, 1.4, hz * 2.4], mul(stone, 1.1));
            bx(m, c, 0.0, [hx * 2.4, 1.2, hz * 2.4], mul(stone, 0.9));
            bx(m, [x + hx * 0.4, z], h * 0.6, [hx * 0.6, 1.0, hz * 0.6], mul(stone, 0.7));
            // a chip
        }
        art::RUIN_SHELL => {
            let t = 2.2;
            bx(m, [x, z - hz + t * 0.5], 0.0, [hx * 2.0, h, t], stone);
            bx(m, [x - hx + t * 0.5, z], 0.0, [t, h * 0.75, hz * 2.0], mul(stone, 0.92));
            bx(m, [x + hx - t * 0.5, z], 0.0, [t, h * 0.55, hz * 2.0], mul(stone, 0.88));
            bx(m, [x, z + hz - t * 0.5], 0.0, [hx * 0.9, h * 0.4, t], mul(stone, 0.85));
            for k in 0..4 {
                bx(m, [x - hx * 0.6 + k as f32 * hx * 0.4, z - hz + t * 0.5], h * 0.45, [2.0, 4.0, t + 0.2], dark);
            }
            bx(m, [x, z], 0.0, [hx * 1.7, 0.5, hz * 1.7], [0.38, 0.36, 0.34]);
        }
        art::SPIRE => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.55, hz * 0.55], h * 0.55, 0.0, stone);
            m.frustum([x, h * 0.55, z], [hx * 0.55, hz * 0.55], [0.0, 0.0], h * 0.45, 0.0, [0.30, 0.32, 0.40]);
            for (dx, dz) in [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)] {
                m.frustum([x + dx * hx, 0.0, z + dz * hz], [hx * 0.3, hz * 0.3], [0.0, 0.0], h * 0.4, 0.0, mul(stone, 0.9));
            }
        }
        art::THRONE_PLINTH => {
            // a great stepped platform with a giant throne on top (the whole piece is one solid block; floors come with multi-level terrain)
            let gold = [1.25, 0.95, 0.30];
            bx(m, c, 0.0, [hx * 2.0, h * 0.18, hz * 2.0], [0.45, 0.42, 0.40]);
            bx(m, c, h * 0.18, [hx * 1.7, h * 0.14, hz * 1.7], [0.50, 0.46, 0.44]);
            bx(m, c, h * 0.32, [hx * 1.4, h * 0.12, hz * 1.4], [0.55, 0.50, 0.46]);
            bx(m, [x, z + hz * 0.95], 0.0, [hx * 0.7, h * 0.16, 5.0], [0.62, 0.55, 0.30]); // the steps
            let y = h * 0.44;
            bx(m, [x, z], y, [hx * 0.7, h * 0.12, hz * 0.7], [0.45, 0.14, 0.16]); // seat
            bx(m, [x, z - hz * 0.4], y, [hx * 0.7, h * 0.5, hz * 0.2], [0.40, 0.12, 0.14]); // back
            for s in [-1.0f32, 1.0] {
                bx(m, [x + s * hx * 0.38, z], y, [hx * 0.1, h * 0.26, hz * 0.6], gold); // arms
                bx(m, [x + s * hx * 0.3, z - hz * 0.4], y + h * 0.5, [hx * 0.1, h * 0.1, hz * 0.22], gold);
                // back finials
            }
            m.frustum([x, y + h * 0.5, z - hz * 0.4], [hx * 0.35, hz * 0.1], [0.0, 0.0], h * 0.14, 0.0, gold);
        }
        art::OBELISK => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.6, hz * 0.6], h * 0.92, 0.0, [0.78, 0.68, 0.46]);
            m.frustum([x, h * 0.92, z], [hx * 0.6, hz * 0.6], [0.0, 0.0], h * 0.08, 0.0, [1.3, 1.0, 0.35]);
            bx(m, [x, z + hz * 0.6 + 0.1], h * 0.3, [hx * 0.5, h * 0.4, 0.3], [0.45, 0.38, 0.25]);
        }
        art::SANDSTONE => {
            bx(m, c, 0.0, [hx * 2.0, h * 0.6, hz * 2.0], [0.82, 0.70, 0.48]);
            bx(m, [x + hx * 0.2, z], h * 0.6, [hx * 1.2, h * 0.4, hz * 1.4], [0.78, 0.66, 0.44]);
        }
        art::MANGROVE => {
            for k in 0..3 {
                let a = k as f32 * 2.1;
                m.cuboid_yaw([x + a.cos() * hx * 0.5, h * 0.3, z + a.sin() * hz * 0.5], [2.4, h * 0.6, 2.4], a, [0.36, 0.26, 0.18]);
            }
            m.frustum([x, h * 0.55, z], [hx, hz], [hx * 0.5, hz * 0.5], h * 0.45, 0.0, [0.16, 0.38, 0.22]);
        }
        art::BIG_TREE => {
            m.frustum([x, 0.0, z], [hx * 0.55, hz * 0.55], [hx * 0.4, hz * 0.4], h * 0.55, 0.0, [0.38, 0.26, 0.16]);
            m.frustum([x, h * 0.35, z], [hx * 1.5, hz * 1.5], [hx * 0.5, hz * 0.5], h * 0.35, 0.3, [0.14, 0.40, 0.20]);
            m.frustum([x, h * 0.62, z], [hx * 1.1, hz * 1.1], [0.0, 0.0], h * 0.38, 0.9, [0.18, 0.46, 0.24]);
        }
        art::BOULDER => {
            for k in 0..3 {
                let s = 0.55 + hash(p, k) * 0.45;
                m.cuboid_yaw(
                    [x + (hash(p, k + 8) - 0.5) * hx * 0.9, h * 0.5 * s, z + (hash(p, k + 3) - 0.5) * hz * 0.9],
                    [hx * 1.4 * s, h * s, hz * 1.4 * s],
                    hash(p, k + 5) * 3.0,
                    mul([0.52, 0.50, 0.48], 0.85 + hash(p, k) * 0.3),
                );
            }
        }
        art::STALAGMITE => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.15, hz * 0.15], h, hash(p, 1), [0.44, 0.42, 0.50]);
            m.frustum([x + hx * 0.8, 0.0, z], [hx * 0.5, hz * 0.5], [0.0, 0.0], h * 0.5, 0.0, [0.38, 0.36, 0.44]);
        }
        art::CRYSTALS => {
            for k in 0..5 {
                let a = k as f32 * 1.26;
                let hh = h * (0.5 + hash(p, k) * 0.5);
                m.frustum(
                    [x + a.cos() * hx * 0.5, 0.0, z + a.sin() * hz * 0.5],
                    [hx * 0.35, hz * 0.35],
                    [0.0, 0.0],
                    hh,
                    a,
                    [0.55 + hash(p, k) * 0.5, 0.95, 1.65],
                );
            }
        }
        art::SCARAB_PILLAR => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.85, hz * 0.85], h * 0.8, 0.0, [0.55, 0.48, 0.34]);
            bx(m, c, h * 0.3, [hx * 2.2, 1.0, hz * 2.2], [0.40, 0.34, 0.24]);
            // a domed shell on top with a beetle on it, and glowing eyes
            m.frustum([x, h * 0.8, z], [hx * 1.1, hz * 1.1], [hx * 0.4, hz * 0.4], h * 0.2, 0.0, [0.22, 0.20, 0.34]);
            bx(m, [x, z + hz * 0.2], h * 0.98, [hx * 1.1, 1.4, hz * 1.4], [0.10, 0.26, 0.30]);
            bx(m, [x, z - hz * 0.2], h * 0.98, [hx * 0.6, 1.0, hz * 0.6], [0.14, 0.34, 0.36]);
            for s in [-1.0f32, 1.0] {
                bx(m, [x + s * hx * 0.3, z + hz * 0.95], h * 0.7, [0.6, 0.6, 0.4], [1.8, 0.5, 1.9]);
            }
            for k in 0..4 {
                let a = k as f32 * 1.57;
                bx(m, [x + a.cos() * hx * 1.1, z + a.sin() * hz * 1.1], 0.0, [1.4, 0.9, 2.0], [0.12, 0.28, 0.32]);
                // small scarabs at the foot
            }
        }
        art::PYLON => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.5, hz * 0.5], h * 0.8, 0.0, [0.30, 0.34, 0.44]);
            bx(m, c, h * 0.8, [hx * 1.4, h * 0.18, hz * 1.4], [0.5, 1.6, 1.9]);
        }
        art::MONOLITH => {
            bx(m, c, 0.0, [hx * 2.0, h, hz * 2.0], [0.12, 0.14, 0.20]);
            for k in 0..5 {
                bx(m, [x, z + hz + 0.1], 3.0 + k as f32 * (h - 6.0) / 5.0, [hx * 1.4, 1.0, 0.3], [0.3, 1.7 - hash(p, k) * 0.7, 1.9]);
            }
        }
        art::FLOATING_ARCH => {
            let col = [0.75, 0.74, 0.80];
            for s in [-1.0f32, 1.0] {
                bx(m, [x + s * hx * 0.8, z], 0.0, [hx * 0.5, h * 0.5, hz * 2.0], col);
            }
            bx(m, c, h * 0.62, [hx * 2.0, h * 0.32, hz * 2.0], [0.82, 0.80, 0.88]); // the keystone hovers above its legs
            bx(m, c, h * 0.55, [hx * 0.8, 0.5, hz * 0.8], [0.5, 1.6, 1.9]);
        }
        art::SKYSCRAPER | art::TWIN_TOWER | art::AD_TOWER | art::BILLBOARD_TOWER => {
            let towers: &[(f32, f32)] = if p.art == art::TWIN_TOWER { &[(-0.5, 1.0), (0.5, 0.85)] } else { &[(0.0, 1.0)] };
            for (k, (dx, hf)) in towers.iter().enumerate() {
                let (w, th) = (if towers.len() > 1 { hx * 0.9 } else { hx * 2.0 }, h * hf);
                let cx = x + dx * hx * 2.0 * 0.5 * if towers.len() > 1 { 1.0 } else { 0.0 };
                bx(m, [cx, z], 0.0, [w, th, hz * 2.0], [0.20 + k as f32 * 0.03, 0.22, 0.28]);
                // rows of windows, some lit
                let rows = (th / 9.0) as i32;
                for r in 0..rows {
                    for c in 0..3 {
                        let lit = hash(p, (r * 3 + c + k as i32 * 40) as u32) < 0.45;
                        if lit {
                            bx(m, [cx - w * 0.3 + c as f32 * w * 0.3, z + hz + 0.15], 4.0 + r as f32 * 9.0, [w * 0.18, 3.0, 0.3], [1.6, 1.4, 0.8]);
                        }
                    }
                }
                bx(m, [cx, z], th, [0.8, th * 0.12, 0.8], [0.6, 0.6, 0.62]); // antenna
            }
            if towers.len() > 1 {
                bx(m, c, h * 0.55, [hx * 0.8, 3.0, hz * 1.2], [0.30, 0.32, 0.38]);
                // the skybridge
            }
            if p.art == art::AD_TOWER || p.art == art::BILLBOARD_TOWER {
                bx(m, [x, z + hz + 0.5], h * 0.6, [hx * 1.6, h * 0.25, 0.6], [1.9, 0.5, 1.6]);
                // a lit ad panel
            }
        }
        art::BOMBED_BLOCK => {
            bx(m, [x - hx * 0.3, z], 0.0, [hx * 1.3, h * 0.9, hz * 2.0], [0.50, 0.47, 0.44]);
            bx(m, [x + hx * 0.5, z], 0.0, [hx * 0.8, h * 0.45, hz * 2.0], [0.46, 0.43, 0.40]);
            bx(m, [x + hx * 0.5, z - hz * 0.3], h * 0.45, [hx * 0.5, h * 0.2, hz * 0.8], [0.44, 0.41, 0.38]); // a broken edge
            for k in 0..4 {
                bx(m, [x + (hash(p, k) - 0.5) * hx * 1.4, z + (hash(p, k + 9) - 0.5) * hz], h * 0.9, [0.5, 4.0 + hash(p, k + 3) * 4.0, 0.5], [0.45, 0.28, 0.2]); // rebar
                bx(m, [x + (hash(p, k + 5) - 0.5) * hx * 2.0, z + hz + 3.0], 0.0, [3.0 + hash(p, k + 2) * 3.0, 1.2, 3.0], [0.40, 0.38, 0.36]);
            }
            for r in 0..3 {
                bx(m, [x - hx * 0.3, z + hz + 0.15], 5.0 + r as f32 * 7.0, [hx * 0.9, 2.5, 0.3], [0.10, 0.11, 0.14]);
            }
        }
        art::MISSION_WALL => {
            let adobe = [0.80, 0.68, 0.50];
            bx(m, c, 0.0, [hx * 2.0, h * 0.8, hz * 2.0], adobe);
            for k in 0..((hx / 5.0) as i32).max(3) {
                let n = ((hx / 5.0) as i32).max(3);
                let fx = -hx + (k as f32 + 0.5) * hx * 2.0 / n as f32;
                bx(m, [x + fx, z], h * 0.8, [hx * 2.0 / n as f32 * 0.6, h * 0.2, hz * 2.2], mul(adobe, 0.92));
            }
            bx(m, [x, z + hz + 0.2], h * 0.35, [hx * 0.3, h * 0.4, 0.4], [0.30, 0.22, 0.16]);
        }
        art::STAR_BASTION => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.8, hz * 0.8], h, 0.0, [0.50, 0.52, 0.46]);
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.8, hz * 0.8], h, std::f32::consts::FRAC_PI_4, [0.48, 0.50, 0.44]);
            bx(m, c, h, [hx * 1.2, 1.4, hz * 1.2], [0.40, 0.40, 0.36]);
        }
        art::TRENCH => {
            bx(m, c, 0.0, [hx * 2.0, 0.4, hz * 2.0], [0.20, 0.15, 0.10]);
            for sgn in [-1.0f32, 1.0] {
                for k in 0..((hx / 3.0) as i32).max(4) {
                    let n = ((hx / 3.0) as i32).max(4) as f32;
                    bx(m, [x - hx + (k as f32 + 0.5) * hx * 2.0 / n, z + sgn * hz], 0.0, [hx * 2.0 / n + 0.2, h, 1.6], [0.62, 0.55, 0.38]);
                }
            }
        }
        art::BUNKER => {
            bx(m, c, 0.0, [hx * 2.0, h * 0.85, hz * 2.0], [0.46, 0.46, 0.44]);
            bx(m, c, h * 0.85, [hx * 2.2, h * 0.2, hz * 2.2], [0.40, 0.42, 0.38]);
            bx(m, [x, z + hz + 0.2], h * 0.5, [hx * 1.2, 1.2, 0.4], [0.05, 0.05, 0.06]);
        }
        art::RADAR_DOME => {
            m.frustum([x, 0.0, z], [hx * 0.4, hz * 0.4], [hx * 0.4, hz * 0.4], h * 0.6, 0.0, [0.55, 0.55, 0.58]);
            m.frustum([x, h * 0.55, z], [hx, hz], [hx * 0.3, hz * 0.3], h * 0.45, 0.0, [0.92, 0.92, 0.94]);
            bx(m, [x, z], h, [1.0, 3.0, 1.0], [1.8, 0.4, 0.4]);
        }
        art::HANGAR => {
            bx(m, c, 0.0, [hx * 2.0, h * 0.6, hz * 2.0], [0.52, 0.54, 0.50]);
            m.frustum([x, h * 0.6, z], [hx, hz], [hx * 0.7, hz * 0.3], h * 0.4, 0.0, [0.40, 0.42, 0.40]);
            bx(m, [x, z + hz + 0.2], 0.0, [hx * 1.0, h * 0.5, 0.4], [0.18, 0.2, 0.22]);
        }
        art::EARTHWORK => {
            bx(m, c, 0.0, [hx * 2.0, 0.6, hz * 2.0], [0.34, 0.40, 0.24]);
            for k in 0..14 {
                let a = k as f32 * std::f32::consts::TAU / 14.0;
                m.cuboid_yaw([x + a.cos() * hx * 0.8, h * 0.5, z + a.sin() * hz * 0.8], [hx * 0.5, h, 5.0], -a, [0.40, 0.34, 0.22]);
            }
        }
        art::MESA => {
            let bands = [[0.72, 0.38, 0.24], [0.80, 0.50, 0.32], [0.66, 0.32, 0.22], [0.84, 0.60, 0.40]];
            for (k, col) in bands.iter().enumerate() {
                let t = k as f32 / 4.0;
                m.frustum(
                    [x, h * t, z],
                    [hx * (1.0 - 0.12 * t), hz * (1.0 - 0.12 * t)],
                    [hx * (1.0 - 0.12 * (t + 0.25)), hz * (1.0 - 0.12 * (t + 0.25))],
                    h * 0.25,
                    0.0,
                    *col,
                );
            }
            bx(m, c, h, [hx * 1.6, 1.0, hz * 1.6], [0.50, 0.45, 0.30]);
        }
        art::HOODOO => {
            for k in 0..5 {
                let t = k as f32 / 5.0;
                bx(
                    m,
                    [x + (hash(p, k) - 0.5) * 1.5, z],
                    h * t,
                    [hx * 2.0 * (1.0 - 0.35 * t), h * 0.2, hz * 2.0 * (1.0 - 0.35 * t)],
                    [0.76 - t * 0.1, 0.46, 0.30],
                );
            }
            bx(m, c, h * 0.98, [hx * 1.6, 2.0, hz * 1.6], [0.55, 0.45, 0.36]);
        }
        art::ROCK_ARCH => {
            for sgn in [-1.0f32, 1.0] {
                bx(m, [x + sgn * hx * 0.75, z], 0.0, [hx * 0.5, h * 0.8, hz * 2.0], [0.74, 0.44, 0.28]);
            }
            bx(m, [x, z], h * 0.78, [hx * 2.0, h * 0.22, hz * 2.0], [0.70, 0.42, 0.26]);
        }
        art::WIZARD_TOWER => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.55, hz * 0.55], h * 0.75, 0.0, [0.50, 0.46, 0.60]);
            m.frustum([x, h * 0.75, z], [hx * 0.8, hz * 0.8], [0.0, 0.0], h * 0.25, 0.0, [0.28, 0.22, 0.50]);
            for r in 0..4 {
                bx(m, [x, z + hz * (1.0 - 0.45 * r as f32 / 4.0)], 6.0 + r as f32 * 8.0, [2.0, 3.0, 0.4], [1.8, 1.4, 0.6]);
            }
            bx(m, [x + hx * 1.4, z], h * 0.8, [2.6, 2.6, 2.6], [0.5, 1.2, 1.9]);
            // a floating orb
        }
        art::MAGIC_CIRCLE => {
            bx(m, c, 0.0, [hx * 2.0, 0.4, hz * 2.0], [0.14, 0.10, 0.22]);
            for k in 0..12 {
                let a = k as f32 * std::f32::consts::TAU / 12.0;
                m.cuboid_yaw([x + a.cos() * hx * 0.85, 0.5, z + a.sin() * hz * 0.85], [hx * 0.3, 0.4, 0.8], -a + 1.57, [0.6, 1.2, 1.9]);
            }
            bx(m, c, 0.4, [hx * 0.7, 0.3, hz * 0.7], [0.5, 0.9, 1.8]);
        }
        art::STANDING_STONES => {
            for k in 0..5 {
                let a = k as f32 * std::f32::consts::TAU / 5.0;
                m.cuboid_yaw(
                    [x + a.cos() * hx * 0.7, h * (0.4 + hash(p, k) * 0.2), z + a.sin() * hz * 0.7],
                    [2.6, h * (0.8 + hash(p, k) * 0.4), 1.6],
                    -a,
                    [0.46, 0.46, 0.50],
                );
            }
            bx(m, c, h * 0.7, [hx * 1.4, 1.0, hz * 1.4], [0.42, 0.42, 0.46]);
        }
        art::PYRAMID => {
            for t in 0..4 {
                let f = 1.0 - t as f32 * 0.22;
                bx(m, c, h * t as f32 / 4.0, [hx * 2.0 * f, h * 0.25, hz * 2.0 * f], [0.16 + t as f32 * 0.02, 0.17, 0.22]);
                bx(m, [x, z + hz * f + 0.2], h * t as f32 / 4.0 + h * 0.2, [hx * 2.0 * f * 0.96, 1.2, 0.4], [0.9, 0.5, 1.8]);
                // lit tier edge
            }
            m.frustum([x, h * 0.98, z], [hx * 0.1, hz * 0.1], [0.0, 0.0], h * 0.1, 0.0, [1.6, 1.4, 0.8]);
            bx(m, [x, z + hz * 0.78 + 0.5], h * 0.35, [hx * 0.6, h * 0.35, 0.6], [1.9, 0.5, 1.5]);
            // a giant lit ad face
        }
        art::CRASHED_SHIP => {
            m.cuboid_yaw([x, h * 0.45, z], [hx * 1.6, h * 0.8, hz * 1.0], 0.15, [0.58, 0.60, 0.66]);
            m.frustum([x + hx * 0.8, 0.0, z], [hz * 0.5, hz * 0.5], [0.0, 0.0], h * 0.9, 0.0, [0.50, 0.52, 0.58]); // a broken nose
            m.cuboid_yaw([x - hx * 0.3, h * 0.5, z + hz * 0.9], [hx * 0.7, 1.4, hz * 0.8], -0.5, [0.44, 0.46, 0.52]); // a wing
            bx(m, [x - hx * 0.9, z], h * 0.2, [4.0, h * 0.5, hz * 0.8], [1.8, 0.7, 0.3]); // a glowing engine
            bx(m, [x - hx * 1.1, z], 0.0, [hx * 0.5, 0.3, hz * 0.8], [0.08, 0.07, 0.06]);
        }
        art::SHIP_SCAR => {
            bx(m, c, 0.0, [hx * 2.0, 0.4, hz * 2.0], [0.10, 0.09, 0.08]);
            for k in 0..9 {
                bx(
                    m,
                    [x - hx + (k as f32 + 0.5) * hx * 2.0 / 9.0, z + (hash(p, k) - 0.5) * hz],
                    0.3,
                    [2.0 + hash(p, k + 5) * 3.0, 0.8, 1.5],
                    [0.40, 0.40, 0.44],
                );
            }
        }
        art::WRECKED_HULL => {
            m.cuboid_yaw([x, h * 0.4, z], [hx * 1.8, h * 0.8, hz * 1.3], 0.1, [0.46, 0.22, 0.18]);
            m.frustum([x + hx * 0.85, 0.0, z], [hz * 0.65, hz * 0.65], [0.0, 0.0], h * 0.7, 0.0, [0.40, 0.20, 0.16]); // the bow
            bx(m, [x - hx * 0.2, z], h * 0.8, [hx * 0.5, h * 0.4, hz * 0.8], [0.62, 0.62, 0.64]); // the bridge
            bx(m, [x - hx * 0.2, z], h * 1.2, [1.0, h * 0.5, 1.0], [0.30, 0.30, 0.32]); // a funnel
            bx(m, [x + hx * 0.3, z + hz * 0.5], h * 0.8, [3.0, 3.0, 3.0], [1.8, 0.6, 0.2]);
            // a fire
        }
        art::ISLAND => {
            // a rocky islet: a ring of sand, stacked rocks, a palm
            bx(m, c, 0.0, [hx * 2.0, 1.0, hz * 2.0], [0.82, 0.74, 0.52]);
            for k in 0..5 {
                let (fx, fz) = (hash(p, k) - 0.5, hash(p, k + 30) - 0.5);
                let s = [hx * (0.5 + hash(p, k + 7) * 0.4), h * (0.4 + hash(p, k + 3) * 0.6), hz * (0.5 + hash(p, k + 5) * 0.4)];
                m.frustum(
                    [x + fx * hx, 0.8, z + fz * hz],
                    [s[0] * 0.5, s[2] * 0.5],
                    [s[0] * 0.25, s[2] * 0.25],
                    s[1],
                    hash(p, k + 11),
                    mul([0.46, 0.43, 0.40], 0.8 + hash(p, k) * 0.4),
                );
            }
            palm(m, [x + hx * 0.35, z - hz * 0.2], h * 1.6, hash(p, 77));
        }
        art::LIGHTHOUSE => {
            // a striped tower on a rock, a gallery and a lamp that glows
            bx(m, c, 0.0, [hx * 2.4, 3.0, hz * 2.4], [0.46, 0.43, 0.40]);
            let bands = 6;
            for b in 0..bands {
                let (y0, bh) = (3.0 + b as f32 * (h - 12.0) / bands as f32, (h - 12.0) / bands as f32);
                let k0 = 1.0 - 0.35 * b as f32 / bands as f32;
                let k1 = 1.0 - 0.35 * (b + 1) as f32 / bands as f32;
                let col = if b % 2 == 0 { [0.95, 0.95, 0.93] } else { [0.80, 0.14, 0.14] };
                m.frustum([x, y0, z], [hx * k0, hz * k0], [hx * k1, hz * k1], bh, 0.0, col);
            }
            bx(m, c, h - 9.0, [hx * 1.8, 1.0, hz * 1.8], dark); // the gallery
            bx(m, c, h - 8.0, [hx * 1.1, 4.5, hz * 1.1], [2.2, 1.9, 0.9]); // the lamp
            m.frustum([x, h - 3.5, z], [hx * 0.8, hz * 0.8], [0.2, 0.2], 3.5, 0.0, [0.80, 0.14, 0.14]);
            // the cap
        }
        art::PALM => palm(m, c, h, hash(p, 3)),
        art::BEACH_HUT => {
            // a striped beach hut with a pitched roof and a door
            for k in 0..5 {
                let col = if k % 2 == 0 { [0.25, 0.55, 0.85] } else { [0.95, 0.95, 0.93] };
                bx(m, [x - hx + hx * 0.4 * (k as f32 + 0.5), z], 0.0, [hx * 0.4, h * 0.7, hz * 2.0], col);
            }
            m.frustum([x, h * 0.7, z], [hx * 1.1, hz * 1.1], [hx * 1.1, 0.4], h * 0.3, 0.0, [0.85, 0.30, 0.22]);
            bx(m, [x, z - hz - 0.1], 0.0, [hx * 0.5, h * 0.5, 0.3], [0.30, 0.20, 0.14]);
        }
        art::CRATER => {
            bx(m, c, 0.0, [hx * 2.0, 0.4, hz * 2.0], [0.30, 0.26, 0.20]);
            for k in 0..10 {
                let a = k as f32 * std::f32::consts::TAU / 10.0;
                bx(m, [x + a.cos() * hx * 0.85, z + a.sin() * hz * 0.85], 0.2, [4.0, 0.6 + hash(p, k) * 0.6, 4.0], [0.38, 0.32, 0.24]);
            }
            bx(m, c, 0.4, [hx * 0.9, 0.2, hz * 0.9], [0.10, 0.09, 0.08]);
        }
        art::BURNING_WRECK | art::WRECK => {
            let burning = p.art == art::BURNING_WRECK;
            bx(m, c, 1.2, [hx * 2.0, h * 0.5, hz * 1.4], [0.18, 0.17, 0.16]);
            bx(m, [x - hx * 0.2, z], 1.2 + h * 0.5, [hx * 1.0, h * 0.4, hz * 1.1], [0.22, 0.2, 0.18]);
            for (dx, dz) in [(-0.7, -0.6), (0.7, -0.6), (-0.7, 0.6), (0.7, 0.6)] {
                bx(m, [x + dx * hx, z + dz * hz], 0.0, [2.0, 2.2, 1.2], [0.05, 0.05, 0.06]);
            }
            if burning {
                for k in 0..4 {
                    bx(
                        m,
                        [x + (hash(p, k) - 0.5) * hx, z + (hash(p, k + 4) - 0.5) * hz],
                        h * 0.9,
                        [1.6, 2.0 + hash(p, k + 8) * 3.0, 1.6],
                        [2.0, 0.8 + hash(p, k) * 0.5, 0.15],
                    );
                }
                bx(m, c, h * 1.6, [2.5, 8.0, 2.5], [0.08, 0.08, 0.09]); // a smoke column
            } else {
                bx(m, [x + hx * 0.3, z], 1.2 + h * 0.5, [hx * 0.4, 0.6, hz * 0.6], [0.35, 0.18, 0.12]);
            }
        }
        art::DRAGON_BODY => {
            let scale = [0.20, 0.42, 0.30];
            bx(m, c, 0.0, [hx * 2.0, h * 0.75, hz * 2.0], scale);
            for k in 0..8 {
                let fx = -hx + (k as f32 + 0.5) * hx * 2.0 / 8.0;
                m.frustum([x + fx, h * 0.75, z], [1.6, 1.6], [0.0, 0.0], 3.0 + hash(p, k) * 3.0, 0.0, [0.55, 0.50, 0.30]);
                // back spikes
            }
            for s in [-1.0f32, 1.0] {
                m.cuboid_yaw([x - hx * 0.3, h * 0.85, z + s * hz * 1.1], [hx * 1.2, 1.0, hz * 0.9], s * 0.35, [0.30, 0.18, 0.24]);
                // folded wings
            }
            bx(m, [x + hx * 0.6, z + hz + 0.1], h * 0.2, [hx * 0.8, h * 0.35, 0.4], [0.75, 0.70, 0.45]);
        }
        art::DRAGON_NECK => {
            m.frustum([x, 0.0, z], [hx, hz], [hx * 0.7, hz * 0.7], h, 0.0, [0.22, 0.46, 0.32]);
            for k in 0..5 {
                bx(m, [x, z], k as f32 * h / 5.0, [hx * 1.3, 0.7, hz * 1.3], [0.55, 0.50, 0.30]);
            }
        }
        art::DRAGON_HEAD => {
            bx(m, c, 0.0, [hx * 1.6, h * 0.7, hz * 2.0], [0.24, 0.48, 0.34]);
            bx(m, [x, z + hz * 0.9], 0.0, [hx * 1.0, h * 0.45, hz * 0.7], [0.20, 0.40, 0.28]); // snout
            for s in [-1.0f32, 1.0] {
                m.frustum([x + s * hx * 0.7, h * 0.7, z - hz * 0.3], [1.2, 1.2], [0.0, 0.0], h * 0.7, 0.0, [0.85, 0.80, 0.60]); // horns
                bx(m, [x + s * hx * 0.5, z + hz * 0.55], h * 0.45, [1.4, 1.6, 0.8], [2.0, 1.3, 0.2]);
                // glowing eyes
            }
        }
        art::DRAGON_TAIL => {
            let n = 5;
            for k in 0..n {
                let t = k as f32 / (n - 1) as f32;
                let w = hz * 2.0 * (1.0 - 0.6 * t);
                bx(
                    m,
                    [x - hx + (k as f32 + 0.5) * hx * 2.0 / n as f32, z + t * hz * 0.5],
                    0.0,
                    [hx * 2.0 / n as f32 + 0.6, h * (1.0 - 0.5 * t), w],
                    [0.20, 0.42, 0.30],
                );
            }
            m.frustum([x + hx * 0.9, 0.0, z + hz * 0.5], [hz * 0.9, hz * 0.9], [0.0, 0.0], h * 1.4, 0.7, [0.55, 0.50, 0.30]);
        }
        _ => bx(m, c, 0.0, [hx * 2.0, h, hz * 2.0], [0.8, 0.2, 0.8]), // unknown art: a loud magenta box
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_sim::recipes::{piece, ART};

    #[test]
    fn every_art_id_has_a_model_that_is_finite_and_inside_a_sane_bound() {
        for a in ART {
            let p = piece(a.id, 300.0, 120.0);
            let m = build(&[p]);
            assert!(!m.v.is_empty() && m.v.len().is_multiple_of(3), "{}", a.name);
            for v in &m.v {
                assert!(v.pos.iter().all(|c| c.is_finite()), "{}", a.name);
                // within the footprint plus a margin (wings and blades may overhang a little), and not buried or floating
                assert!(
                    (v.pos[0] - 300.0).abs() <= a.half[0] * 1.6 + 12.0 && (v.pos[2] - 120.0).abs() <= a.half[2] * 2.4 + 12.0,
                    "{} spills out at {:?}",
                    a.name,
                    v.pos
                );
                assert!(v.pos[1] >= -0.01 && v.pos[1] <= a.half[1] * 2.0 * 1.6 + 14.0, "{} height {}", a.name, v.pos[1]);
            }
            assert!(m.v.len() < 3_600, "{} is {} vertices: keep models cheap", a.name, m.v.len());
        }
    }

    #[test]
    fn whatever_can_be_walked_over_is_drawn_lower_than_a_step_and_whatever_stands_stops_you() {
        let step = pixbots_sim::world::STEP_UP * pixbots_sim::STANDARD_BOT_SCALE;
        let (mut flat, mut tall) = (0, Vec::new());
        for a in ART {
            for at in [[300.0, 120.0], [-210.0, 44.0], [95.0, -333.0]] {
                let mut all = vec![piece(a.id, at[0], at[1])];
                if a.class == Class::Destructible {
                    all.push(Piece { art: ART_RUBBLE, class: Class::Rough, half: [a.half[0], 1.0, a.half[2]], ..all[0] });
                    // what is left of it
                }
                for p in all.iter().filter(|p| !p.stands() && p.art != art::GEYSER) {
                    flat += 1;
                    let top = build(&[*p]).v.iter().map(|v| v.pos[1]).fold(0.0, f32::max);
                    if top > step {
                        tall.push(format!("{} ({top:.1} m)", a.name));
                    }
                }
            }
        }
        assert!(tall.is_empty(), "walked through, but drawn higher than a step ({step:.1} m): {tall:?}");
        assert!(flat > 30, "{flat}"); // (a geyser's jet is water: it is walked through, and it hurts)
    }

    #[test]
    fn no_model_sticks_out_of_the_box_that_stops_you_at_a_bots_height() {
        let step = pixbots_sim::world::STEP_UP * pixbots_sim::STANDARD_BOT_SCALE;
        let mut wide = Vec::new();
        for a in ART.iter().filter(|a| a.class != Class::Water) {
            let p = piece(a.id, 300.0, 120.0);
            if !p.stands() {
                continue;
            }
            let out = |v: [f32; 3]| ((v[0] - p.centre[0]).abs() - p.half[0]).max((v[2] - p.centre[2]).abs() - p.half[2]);
            let worst = build(&[p]).v.iter().filter(|v| v.pos[1] > step && v.pos[1] < 9.0).map(|v| out(v.pos)).fold(0.0, f32::max);
            if worst > 2.5 {
                wide.push(format!("{} ({worst:.1} m)", a.name));
            }
        }
        assert!(wide.is_empty(), "drawn outside the box that stops a bot: {wide:?}");
    }

    #[test]
    fn a_full_table_of_every_family_stays_inside_the_triangle_budget() {
        use pixbots_sim::{recipes, MapLayout};
        for f in recipes::Family::ALL {
            let pieces = recipes::build(f, &MapLayout::single(), 3, 2);
            let tris = build(&pieces).v.len() / 3;
            assert!(tris < 40_000, "{f:?}: {tris} triangles");
        }
    }

    #[test]
    fn broken_pieces_leave_rubble_and_class_marks_exist_for_non_blockers() {
        let mut p = piece(art::HAYSTACK, 0.0, 0.0);
        p.art = ART_RUBBLE;
        p.class = Class::Rough;
        assert!(!build(&[p]).v.is_empty());
        let cover = piece(art::BARRICADE, 0.0, 0.0);
        let blocker = piece(art::CRATES, 0.0, 0.0);
        let (mut a, mut b) = (Mesh::new(), Mesh::new());
        mark(&mut a, &cover);
        mark(&mut b, &blocker);
        assert!(!a.v.is_empty() && b.v.is_empty());
    }
}
