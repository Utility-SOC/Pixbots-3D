//! The shop's shelves: one bay per maker (docs/SHOP_SHELVES.md). A bay is 800 wide and 700 tall, built in a local frame with x along the wall from 0 to
//! `BAY_W`, y up from the floor, and its front toward +z. From the top: a lit header sign in the maker's colour and pattern; a shelf of three display bots;
//! a shelf of bot boxes; a shelf of tile (part) boxes beside a run of guide books; and a bottom shelf of overstocked bot boxes. How many of the places are
//! filled follows the maker's stock level (`pixbots_build::stock`): a place is filled when its own fixed random number is below the level, a bare place
//! keeps its price tag and a pale dust patch.
use crate::scenery::{glow, glyph_rows, scale, Mesh, BRANDS};
use pixbots_build::stock::{slot_filled, slot_hash};

type V3 = [f32; 3];

pub const BAY_W: f32 = 800.0;
#[cfg(test)]
pub const BAY_H: f32 = 700.0;
pub const SHELF_DEPTH: f32 = 150.0;
const LEVEL_H: f32 = 140.0;
const WOOD: V3 = [0.42, 0.30, 0.20];
const CARD: V3 = [0.95, 0.94, 0.90];

/// One bay for `maker` (0..7) at stock `level` (0..1), in the current placement of `m`.
pub fn build_bay(m: &mut Mesh, maker: usize, level: f32) {
    let maker = maker.min(7);
    let (_, accent, pattern, letter) = BRANDS[maker];
    // uprights and planks
    for x in [0.0, BAY_W * 0.5, BAY_W] {
        m.cuboid([x, 280.0, 0.0], [8.0, 560.0, SHELF_DEPTH], scale(WOOD, 0.85));
    }
    for l in 0..4 {
        m.cuboid([BAY_W * 0.5, l as f32 * LEVEL_H + 4.0, 0.0], [BAY_W, 8.0, SHELF_DEPTH], WOOD);
    }
    m.cuboid([BAY_W * 0.5, 4.0 * LEVEL_H + 4.0, 0.0], [BAY_W, 8.0, SHELF_DEPTH], WOOD); // the top of the unit
    header(m, maker, accent, pattern, letter);
    // top shelf: three display bots on plinths
    let base3 = 3.0 * LEVEL_H + 8.0;
    for i in 0..3 {
        let cx = 140.0 + i as f32 * 260.0;
        if slot_filled(level, slot_hash(maker, 3, i, 0)) {
            m.cuboid([cx, base3 + 3.0, 0.0], [84.0, 6.0, 56.0], [0.90, 0.89, 0.86]);
            mini_bot(m, maker, cx, base3 + 6.0);
        } else {
            bare(m, cx, base3, 84.0);
        }
    }
    // second shelf: bot boxes
    for i in 0..4 {
        let cx = 100.0 + i as f32 * 200.0;
        let base = 2.0 * LEVEL_H + 8.0;
        if slot_filled(level, slot_hash(maker, 2, i, 0)) {
            bot_box(m, maker, cx, base, 170.0, 100.0 + slot_hash(maker, 2, i, 1) * 20.0, 110.0, accent, pattern);
        } else {
            bare(m, cx, base, 170.0);
        }
    }
    // third shelf: tile boxes on the left, guide books on the right
    let base1 = LEVEL_H + 8.0;
    for i in 0..8 {
        let cx = 24.0 + i as f32 * 50.0;
        if slot_filled(level, slot_hash(maker, 1, i, 0)) {
            tile_box(m, maker, cx, base1, accent, i);
        } else {
            bare(m, cx, base1, 44.0);
        }
    }
    let mut x = 440.0;
    let mut i = 0;
    while x < BAY_W - 14.0 {
        let fat = slot_hash(maker, 1, 20 + i, 2) < 0.18;
        let w = if fat { 34.0 } else { 12.0 + slot_hash(maker, 1, 20 + i, 1) * 8.0 };
        if x + w > BAY_W - 6.0 {
            break;
        }
        if slot_filled(level, slot_hash(maker, 1, 20 + i, 0)) {
            guide_book(m, maker, x + w * 0.5, base1, w, 82.0 + slot_hash(maker, 1, 20 + i, 3) * 38.0, accent, fat);
        } else {
            bare(m, x + w * 0.5, base1, w);
        }
        x += w + 1.2;
        i += 1;
    }
    // bottom shelf: overstock
    for i in 0..4 {
        let cx = 100.0 + i as f32 * 200.0;
        if slot_filled(level, slot_hash(maker, 0, i, 0)) {
            bot_box(m, maker, cx, 8.0, 170.0, 110.0, 110.0, accent, pattern);
        } else {
            bare(m, cx, 8.0, 170.0);
        }
    }
}

/// An empty place: a pale patch where the dust did not settle, and the price tag still on the plank's edge.
fn bare(m: &mut Mesh, cx: f32, base: f32, w: f32) {
    m.cuboid([cx, base + 0.3, -6.0], [w * 0.92, 0.6, SHELF_DEPTH * 0.62], scale(WOOD, 1.3));
    m.cuboid([cx, base - 3.0, SHELF_DEPTH * 0.5 + 0.4], [(w * 0.4).min(22.0), 6.0, 0.8], CARD);
}

/// The sign over the bay: a dark frame, the maker's tinted field, the pattern across it and the block letter lit at the left.
fn header(m: &mut Mesh, maker: usize, accent: V3, pattern: u8, letter: char) {
    let (cy, h, z) = (640.0, 96.0, 8.0);
    m.cuboid([BAY_W * 0.5, cy, z], [BAY_W - 40.0, h, 8.0], [0.07, 0.07, 0.09]);
    m.cuboid([BAY_W * 0.5, cy, z + 4.5], [BAY_W - 56.0, h - 16.0, 1.0], scale(accent, 0.30));
    let lit = glow([accent[0] * 1.15, accent[1] * 1.15, accent[2] * 1.15]);
    let px = 9.0;
    for (r, bits) in glyph_rows(letter).iter().enumerate() {
        for col in 0..5 {
            if bits >> (4 - col) & 1 == 1 {
                m.cuboid([70.0 + col as f32 * px, cy + 3.0 * px - r as f32 * px * 0.9 + 1.0, z + 5.5], [px - 1.0, px * 0.9 - 1.0, 1.0], lit);
            }
        }
    }
    pattern_band(m, [BAY_W * 0.5 + 60.0, cy, z + 5.2], BAY_W - 260.0, h - 30.0, accent, pattern, maker);
}

/// The maker's pattern as a band of small blocks on a front face: `c` its centre, in the plane z = c.z.
fn pattern_band(m: &mut Mesh, c: V3, w: f32, h: f32, accent: V3, pattern: u8, _maker: usize) {
    let (bright, mid) = (scale(accent, 0.85), scale(accent, 0.55));
    let n = (w / (h * 0.55)).floor().max(3.0) as i32;
    let cell = w / n as f32;
    for k in 0..n {
        let x = c[0] - w * 0.5 + (k as f32 + 0.5) * cell;
        match pattern {
            0 => {
                let s = h * if k % 2 == 0 { 0.9 } else { 0.5 };
                m.cuboid([x, c[1], c[2]], [s.min(cell * 0.9), s, 0.8], if k % 2 == 0 { bright } else { mid });
            }
            1 => {
                for row in 0..2 {
                    m.cuboid(
                        [x + if row == 1 { cell * 0.25 } else { -cell * 0.25 }, c[1] + (row as f32 - 0.5) * h * 0.5, c[2]],
                        [cell * 0.5, h * 0.4, 0.8],
                        mid,
                    );
                }
            }
            2 => m.cuboid([x, c[1], c[2]], [cell * 0.35, h, 0.8], if k % 2 == 0 { bright } else { mid }),
            3 => m.cuboid([x, c[1] + if k % 2 == 0 { h * 0.2 } else { -h * 0.2 }, c[2]], [cell * 0.8, h * 0.35, 0.8], bright),
            4 => {
                for row in 0..3 {
                    m.cuboid([x, c[1] + (row as f32 - 1.0) * h * 0.32, c[2]], [cell * 0.28, cell * 0.28, 0.8], bright);
                }
            }
            5 => {
                m.cuboid([x, c[1], c[2]], [cell, h * 0.1, 0.8], mid);
                if k % 2 == 0 {
                    m.cuboid([x, c[1] + h * 0.22, c[2]], [h * 0.1, h * 0.45, 0.8], bright);
                }
            }
            7 => {
                // leaves in pairs along a stem
                m.cuboid([x, c[1], c[2]], [cell, h * 0.08, 0.8], mid);
                m.cuboid_yaw([x, c[1] + h * 0.22, c[2]], [cell * 0.7, h * 0.18, 0.8], 0.8, bright);
                m.cuboid_yaw([x, c[1] - h * 0.22, c[2]], [cell * 0.7, h * 0.18, 0.8], -0.8, bright);
            }
            _ => {
                m.cuboid([x, c[1], c[2]], [cell * 0.12, h, 0.8], mid);
                m.cuboid([x, c[1] + (k % 3 - 1) as f32 * h * 0.3, c[2]], [cell, h * 0.1, 0.8], mid);
            }
        }
    }
}

/// A flat game box of a bot: the maker's colour, a pale name band, a dark picture panel with a small bot silhouette, the pattern along the foot.
#[allow(clippy::too_many_arguments)]
fn bot_box(m: &mut Mesh, maker: usize, cx: f32, base: f32, w: f32, h: f32, d: f32, accent: V3, pattern: u8) {
    let body = scale(accent, 0.72);
    m.cuboid([cx, base + h * 0.5, -SHELF_DEPTH * 0.5 + d * 0.5 + 6.0], [w, h, d], body);
    let z = -SHELF_DEPTH * 0.5 + d + 6.5;
    m.cuboid([cx, base + h * 0.9, z], [w * 0.86, h * 0.12, 0.8], CARD); // the name band
    m.cuboid([cx, base + h * 0.55, z], [w * 0.86, h * 0.5, 0.8], scale(accent, 0.22)); // the picture panel
    let bright = scale(accent, 1.0);
    // the bot in the picture: head, torso, two legs, two arms
    let (px, py) = (cx, base + h * 0.55);
    m.cuboid([px, py + h * 0.17, z + 0.7], [w * 0.07, h * 0.09, 0.6], bright);
    m.cuboid([px, py + h * 0.04, z + 0.7], [w * 0.14, h * 0.2, 0.6], bright);
    for s in [-1.0f32, 1.0] {
        m.cuboid([px + s * w * 0.05, py - h * 0.14, z + 0.7], [w * 0.05, h * 0.18, 0.6], bright);
        m.cuboid([px + s * w * 0.11, py + h * 0.03, z + 0.7], [w * 0.04, h * 0.18, 0.6], bright);
    }
    pattern_band(m, [cx, base + h * 0.2, z + 0.1], w * 0.86, h * 0.2, accent, pattern, maker);
}

/// A small tile box: a cube in the maker's colour with a pale window, a hex-ish chip in it and a rarity pip.
fn tile_box(m: &mut Mesh, maker: usize, cx: f32, base: f32, accent: V3, i: usize) {
    let h = 40.0 + slot_hash(maker, 1, i, 1) * 8.0;
    m.cuboid([cx, base + h * 0.5, -10.0], [42.0, h, 58.0], scale(accent, 0.7));
    let z = -10.0 + 29.5;
    m.cuboid([cx, base + h * 0.55, z], [30.0, h * 0.5, 0.8], CARD);
    m.cuboid([cx, base + h * 0.55, z + 0.7], [16.0, h * 0.3, 0.6], scale(accent, 0.9));
    m.cuboid([cx, base + h * 0.55, z + 0.7], [h * 0.3, 8.0, 0.6], scale(accent, 0.9));
    let rar = [[0.75, 0.75, 0.75], [0.35, 0.85, 0.40], [0.30, 0.55, 0.95], [0.70, 0.35, 0.90], [0.95, 0.70, 0.20]];
    let r = (slot_hash(maker, 1, i, 2) * 5.0) as usize % 5;
    m.cuboid([cx + 14.0, base + h * 0.2, z + 0.3], [6.0, 6.0, 0.8], rar[r]);
}

/// A guide book standing on the shelf with its spine to the front: the maker's colour, a pale band, a dark title strip; a fat strategy guide has two bands.
#[allow(clippy::too_many_arguments)]
fn guide_book(m: &mut Mesh, maker: usize, cx: f32, base: f32, w: f32, h: f32, accent: V3, fat: bool) {
    let shade = 0.55 + slot_hash(maker, 1, (cx as usize) % 97, 4) * 0.35;
    m.cuboid([cx, base + h * 0.5, -6.0], [w, h, 64.0], scale(accent, shade));
    let z = -6.0 + 32.4;
    m.cuboid([cx, base + h * 0.86, z], [w * 0.9, h * 0.07, 0.6], CARD);
    m.cuboid([cx, base + h * 0.14, z], [w * 0.9, h * 0.07, 0.6], CARD);
    m.cuboid([cx, base + h * 0.55, z], [w * 0.45, h * 0.4, 0.6], scale(accent, 0.25)); // the title strip
    if fat {
        m.cuboid([cx, base + h * 0.7, z + 0.2], [w * 0.9, h * 0.05, 0.6], [0.90, 0.78, 0.30]);
    }
}

/// A display model of the maker's bot, built from a few boxes (about 100 tall, 60 wide), standing at `cx` on `base`.
fn mini_bot(m: &mut Mesh, maker: usize, cx: f32, base: f32) {
    let mut b = |x: f32, y: f32, z: f32, sx: f32, sy: f32, sz: f32, c: V3| m.cuboid([cx + x, base + y, z], [sx, sy, sz], c);
    match maker {
        // Farsight: lithe, a big lens for a head, camo plates, a long gun
        0 => {
            let (tan, olive, dark) = ([0.62, 0.58, 0.40], [0.30, 0.40, 0.25], [0.16, 0.18, 0.20]);
            for s in [-1.0f32, 1.0] {
                b(s * 10.0, 22.0, 0.0, 9.0, 44.0, 9.0, tan);
                b(s * 21.0, 62.0, 0.0, 7.0, 34.0, 7.0, olive);
            }
            b(0.0, 62.0, 0.0, 26.0, 34.0, 18.0, tan);
            b(-6.0, 70.0, 9.5, 10.0, 12.0, 1.0, olive);
            b(7.0, 54.0, 9.5, 9.0, 10.0, 1.0, olive);
            b(0.0, 92.0, 0.0, 30.0, 28.0, 26.0, dark);
            b(0.0, 92.0, 14.0, 22.0, 20.0, 2.0, glow([0.3, 0.9, 0.9]));
            b(23.0, 62.0, 20.0, 5.0, 5.0, 44.0, dark);
        }
        // Aegis: a knight, wide pauldrons, a shield, a plumed helm
        1 => {
            let (steel, gold, dark) = ([0.55, 0.68, 0.85], [0.95, 0.78, 0.22], [0.14, 0.15, 0.20]);
            for s in [-1.0f32, 1.0] {
                b(s * 12.0, 18.0, 0.0, 16.0, 36.0, 16.0, steel);
                b(s * 12.0, 8.0, 0.0, 18.0, 8.0, 18.0, gold);
                b(s * 28.0, 68.0, 0.0, 22.0, 16.0, 26.0, steel);
                b(s * 28.0, 77.0, 0.0, 22.0, 2.0, 26.0, gold);
            }
            b(0.0, 53.0, 0.0, 40.0, 34.0, 24.0, steel);
            b(0.0, 56.0, 12.5, 14.0, 14.0, 1.0, gold);
            b(-36.0, 50.0, 8.0, 4.0, 40.0, 28.0, steel);
            b(-36.0, 50.0, 8.0, 5.0, 8.0, 30.0, gold);
            b(0.0, 88.0, 0.0, 22.0, 22.0, 22.0, steel);
            b(0.0, 88.0, 11.5, 14.0, 3.0, 1.0, dark);
            b(0.0, 104.0, -2.0, 4.0, 16.0, 12.0, gold);
        }
        // Shadow: art deco, a stepped tower with gold bands and a tall fin
        2 => {
            let (violet, gold) = ([0.40, 0.20, 0.58], [0.88, 0.72, 0.30]);
            for s in [-1.0f32, 1.0] {
                b(s * 9.0, 17.0, 0.0, 10.0, 34.0, 10.0, violet);
            }
            for (k, (w, hgt)) in [(34.0f32, 16.0f32), (28.0, 16.0), (22.0, 14.0)].iter().enumerate() {
                let y = 42.0 + [0.0, 17.0, 34.0][k];
                b(0.0, y, 0.0, *w, *hgt, 20.0 - 2.0 * k as f32, violet);
                b(0.0, y - hgt * 0.5, 0.0, w + 3.0, 2.0, 22.0 - 2.0 * k as f32, gold);
            }
            for k in 0..3 {
                b(0.0, 60.0 + k as f32 * 3.0, 10.5, 4.0 + 6.0 * k as f32, 1.5, 0.8, gold);
                // a sunburst on the chest
            }
            b(0.0, 104.0, 0.0, 5.0, 26.0, 16.0, gold);
        }
        // Velocity: sleek, white and orange, a V-fin and a shoulder launcher
        3 => {
            let (white, orange, dark) = ([0.93, 0.94, 0.96], [0.95, 0.55, 0.15], [0.20, 0.22, 0.26]);
            for s in [-1.0f32, 1.0] {
                b(s * 8.0, 20.0, 0.0, 10.0, 40.0, 12.0, white);
                b(s * 8.0, 4.0, 4.0, 11.0, 6.0, 20.0, orange);
                b(s * 26.0, 72.0, 6.0, 10.0, 10.0, 30.0, orange);
                b(s * 7.0, 100.0, -2.0, 3.0, 20.0, 3.0, orange);
            }
            b(0.0, 58.0, 0.0, 28.0, 30.0, 18.0, white);
            b(0.0, 66.0, 0.0, 30.0, 10.0, 20.0, orange);
            b(0.0, 86.0, 0.0, 18.0, 16.0, 16.0, white);
            b(0.0, 86.0, 8.5, 14.0, 3.0, 1.0, glow([1.0, 0.6, 0.2]));
            b(0.0, 52.0, -14.0, 14.0, 20.0, 8.0, dark);
        }
        // Keeneye: an AWACS: a rotodome on a pylon, wing fairings, a radar nose, sensor pods
        4 => {
            let (ivory, brass, green) = ([0.95, 0.94, 0.88], [0.80, 0.62, 0.25], [0.35, 0.85, 0.40]);
            for s in [-1.0f32, 1.0] {
                b(s * 9.0, 15.0, 0.0, 10.0, 30.0, 10.0, brass);
                b(s * 24.0, 46.0, 0.0, 8.0, 8.0, 16.0, green);
            }
            b(0.0, 44.0, 0.0, 34.0, 24.0, 36.0, ivory);
            b(0.0, 50.0, 0.0, 62.0, 4.0, 18.0, brass);
            b(0.0, 46.0, 22.0, 14.0, 12.0, 12.0, brass);
            b(0.0, 66.0, 0.0, 4.0, 16.0, 4.0, brass);
            b(0.0, 77.0, 0.0, 44.0, 6.0, 44.0, ivory);
            b(0.0, 81.0, 0.0, 30.0, 2.0, 30.0, green);
        }
        // Prime: construction equipment: tracks, a cab with a roll cage and beacon, a boom and a bucket, hazard stripes
        5 => {
            let (yellow, dark) = ([0.92, 0.76, 0.15], [0.17, 0.17, 0.19]);
            for s in [-1.0f32, 1.0] {
                b(s * 18.0, 14.0, 0.0, 14.0, 28.0, 38.0, dark);
            }
            b(0.0, 42.0, -2.0, 40.0, 28.0, 32.0, yellow);
            for k in 0..4 {
                b(-20.0 + k as f32 * 10.0, 30.0, 14.5, 5.0, 4.0, 1.0, if k % 2 == 0 { dark } else { yellow });
            }
            for (sx, sz) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                b(sx * 19.0, 66.0, -2.0 + sz * 15.0, 3.0, 26.0, 3.0, dark);
            }
            b(0.0, 80.0, -2.0, 42.0, 3.0, 34.0, yellow);
            b(0.0, 85.0, -2.0, 8.0, 6.0, 8.0, glow([1.0, 0.6, 0.1]));
            b(14.0, 50.0, 26.0, 8.0, 8.0, 44.0, yellow);
            b(14.0, 44.0, 50.0, 24.0, 16.0, 12.0, dark);
        }
        // Gridwork: glossy black panels with an amber grid and a glowing strip
        6 => {
            let (black, amber) = ([0.06, 0.06, 0.08], [1.0, 0.65, 0.15]);
            for s in [-1.0f32, 1.0] {
                b(s * 9.0, 19.0, 0.0, 10.0, 38.0, 10.0, black);
                b(s * 9.0, 19.0, 5.5, 1.2, 36.0, 0.6, glow(amber));
                b(s * 21.0, 56.0, 0.0, 7.0, 34.0, 8.0, black);
            }
            b(0.0, 56.0, 0.0, 32.0, 38.0, 18.0, black);
            for k in 0..3 {
                b(-10.0 + k as f32 * 10.0, 56.0, 9.5, 1.2, 34.0, 0.6, glow(amber));
            }
            for k in 0..2 {
                b(0.0, 46.0 + k as f32 * 20.0, 9.5, 30.0, 1.2, 0.6, glow(amber));
            }
            b(0.0, 86.0, 0.0, 20.0, 14.0, 14.0, black);
            b(0.0, 86.0, 7.5, 16.0, 3.0, 1.0, glow(amber));
        }
        // Heartwood: a treant: root feet, a bark trunk with a moss back, branch arms with leaf hands, a leaf canopy over amber eyes
        _ => {
            let (bark, dark, moss, leaf, amber) = ([0.36, 0.24, 0.14], [0.22, 0.14, 0.08], [0.35, 0.52, 0.22], [0.30, 0.62, 0.28], [1.0, 0.65, 0.15]);
            for s in [-1.0f32, 1.0] {
                b(s * 10.0, 18.0, 0.0, 12.0, 36.0, 12.0, bark);
                b(s * 14.0, 3.0, 8.0, 10.0, 6.0, 22.0, dark); // roots splaying out at the foot
                b(s * 26.0, 58.0, 0.0, 8.0, 36.0, 8.0, dark);
                b(s * 28.0, 80.0, 0.0, 14.0, 6.0, 14.0, leaf); // leaf hands
            }
            b(0.0, 56.0, 0.0, 34.0, 40.0, 22.0, bark);
            b(0.0, 56.0, -13.0, 30.0, 34.0, 4.0, moss); // the mossy back
            b(0.0, 56.0, 11.5, 8.0, 14.0, 1.0, glow(amber)); // a glowing knot in the chest
            b(0.0, 88.0, 0.0, 22.0, 20.0, 20.0, bark);
            b(-5.0, 90.0, 10.5, 4.0, 4.0, 1.0, glow(amber));
            b(5.0, 90.0, 10.5, 4.0, 4.0, 1.0, glow(amber));
            for k in 0..5 {
                b((k as f32 - 2.0) * 7.0, 106.0 + (2 - (k as i32 - 2).abs()) as f32 * 3.0, -2.0, 7.0, 14.0, 7.0, if k % 2 == 0 { leaf } else { moss });
                // a leaf crest
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn bay(maker: usize, level: f32) -> Mesh {
        let mut m = Mesh::new();
        m.place([0.0; 3], 0.0);
        build_bay(&mut m, maker, level);
        m
    }
    fn dist(a: V3, b: V3) -> f32 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    #[test]
    fn a_fuller_stock_level_puts_more_on_the_shelves_and_a_full_bay_fits_the_budget() {
        for maker in 0..8 {
            let counts: Vec<usize> = [0.0, 0.25, 0.5, 0.75, 1.0].iter().map(|l| bay(maker, *l).v.len() / 36).collect();
            assert!(counts.windows(2).all(|w| w[0] < w[1]), "maker {maker}: boxes rise with the level: {counts:?}");
            assert!(counts[0] > 40, "even a bare bay has its sign, planks, tags and dust patches: {}", counts[0]);
            assert!(counts[4] < 650, "the budget: {} boxes", counts[4]);
        }
    }

    #[test]
    fn everything_stays_inside_the_bay_and_is_finite() {
        for maker in 0..8 {
            let m = bay(maker, 1.0);
            for v in &m.v {
                assert!(v.pos.iter().chain(v.normal.iter()).chain(v.color.iter()).all(|c| c.is_finite()));
                assert!(v.pos[0] >= -8.0 && v.pos[0] <= BAY_W + 8.0, "x {}", v.pos[0]);
                assert!(v.pos[1] >= -1.0 && v.pos[1] <= BAY_H, "y {}", v.pos[1]);
                assert!(v.pos[2] >= -SHELF_DEPTH * 0.5 - 1.0 && v.pos[2] <= SHELF_DEPTH * 0.5 + 12.0, "z {}", v.pos[2]);
            }
        }
    }

    #[test]
    fn each_makers_bay_is_in_its_own_colours_and_the_eight_are_different() {
        let mut sigs = std::collections::HashSet::new();
        for maker in 0..8 {
            let m = bay(maker, 1.0);
            let accent = BRANDS[maker].1;
            let near = |c: V3, k: f32| dist(c, scale(accent, k)) < 0.12;
            let shares: Vec<usize> = [0.72, 0.55, 0.30].iter().map(|k| m.v.iter().filter(|v| near(v.color, *k)).count()).collect();
            assert!(shares.iter().sum::<usize>() > 400, "{} carries its colour: {shares:?}", BRANDS[maker].0);
            sigs.insert(m.v.len());
        }
        assert_eq!(sigs.len(), 8, "eight different bays");
    }

    #[test]
    fn the_display_bots_are_eight_different_models_each_in_its_makers_look() {
        let mut sigs = std::collections::HashSet::new();
        for maker in 0..8 {
            let mut m = Mesh::new();
            m.place([0.0; 3], 0.0);
            mini_bot(&mut m, maker, 0.0, 0.0);
            let n = m.v.len() / 36;
            assert!((10..=40).contains(&n), "maker {maker}: {n} boxes");
            let (top, wide) = (m.v.iter().map(|v| v.pos[1]).fold(f32::MIN, f32::max), m.v.iter().map(|v| v.pos[0].abs()).fold(0.0f32, f32::max));
            assert!(top > 70.0 && top < 125.0 && wide < 45.0, "maker {maker}: {top} tall, {wide} wide");
            sigs.insert((n, top as i32));
        }
        assert_eq!(sigs.len(), 8);
    }

    #[test]
    fn a_bare_place_keeps_its_price_tag_and_a_dust_patch() {
        let (bare_bay, full) = (bay(1, 0.0), bay(1, 1.0));
        let tags = |m: &Mesh| m.v.iter().filter(|v| dist(v.color, CARD) < 0.02 && v.pos[2] > SHELF_DEPTH * 0.5).count();
        assert!(tags(&bare_bay) > 0 && tags(&full) == 0, "price tags show on bare places only: {} vs {}", tags(&bare_bay), tags(&full));
    }
}
