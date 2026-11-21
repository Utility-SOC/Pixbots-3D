//! The makers' reps: the "men in black" of the shop. Each is the Quiet Detail's body (a tall charcoal bell, a visor slit, a chest plate, no arms,
//! no hum, no hop) coded to one maker the way a trainer class or a duelist is coded to a type: a headgear silhouette you can read at a glance, a
//! three-colour scheme (the maker's wall-ad colour, a secondary, and an accessory colour that goes on the shoes, belt, tie plate and trim), a
//! visor that matches, and one or two floating or hanging props (a familiar orb, a radar dish, rune shards) since the figures have no hands.
//!
//! The brand numbers are `scenery::BRANDS` (the wall ads), so a rep's colour is the same colour as that maker's advert on the shop wall.
//! Standing on y = 0, facing +Z, about 55 to 70 units tall (Frank is 42).

use crate::scenery::{glow, scale, Mesh, BRANDS};

type V3 = [f32; 3];

const BLACK: V3 = [0.055, 0.055, 0.07];
const DARK: V3 = [0.12, 0.12, 0.15];

/// One rep's look, as data: the three colours that code the maker, and what to look for.
#[derive(Clone, Copy, Debug)]
pub struct RepStyle {
    /// Index into `scenery::BRANDS` (0 Farsight, 1 Aegis, 2 Shadow, 3 Velocity, 4 Keeneye, 5 Prime, 6 Gridwork).
    pub brand: usize,
    /// The trainer-class name of the figure.
    pub class: &'static str,
    /// The maker's colour: headgear, chest piece, glow.
    pub primary: V3,
    /// The second colour: trim bands, shoulder pieces, hat bands.
    pub secondary: V3,
    /// The accessory colour: shoes, belt, tie plate, pins.
    pub accessory: V3,
    /// What the silhouette says.
    pub tell: &'static str,
}

pub fn style(brand: usize) -> RepStyle {
    let b = brand % 7;
    let p = BRANDS[b].1;
    match b {
        0 => RepStyle { brand: 0, class: "Spotter", primary: p, secondary: [0.92, 0.94, 0.97], accessory: [0.85, 0.20, 0.22], tell: "a monocle lens, a red head fin, a long scope tube on the back" },
        1 => RepStyle { brand: 1, class: "Operator", primary: p, secondary: [0.36, 0.40, 0.24], accessory: [0.95, 0.75, 0.15], tell: "a low helmet with rails, shoulder plates, a plate carrier with pouches, hazard stencils" },
        2 => RepStyle { brand: 2, class: "Warlock", primary: p, secondary: [0.30, 0.45, 0.22], accessory: [0.90, 0.86, 0.74], tell: "a tall pointed hat, a long moss cloak, a floating rune orb with a bone ring" },
        3 => RepStyle { brand: 3, class: "Marshal", primary: p, secondary: [0.62, 0.42, 0.22], accessory: [0.75, 0.78, 0.82], tell: "a wide-brim hat, a bolo tie, a star badge, spurs, shoulder fringe" },
        4 => RepStyle { brand: 4, class: "Croupier", primary: p, secondary: [0.80, 0.62, 0.25], accessory: [0.95, 0.94, 0.88], tell: "a stepped deco hat with a radar dish, brass trim, a die for a tie pin, dice floating at the sides" },
        5 => RepStyle { brand: 5, class: "Foreman", primary: p, secondary: [0.20, 0.20, 0.22], accessory: [0.95, 0.95, 0.95], tell: "a hard hat with a lamp and goggles, a hi-vis vest, hazard belt, tool belt, rivets" },
        _ => RepStyle { brand: 6, class: "Conductor", primary: p, secondary: [0.95, 0.95, 0.97], accessory: [0.95, 0.78, 0.25], tell: "a gold crest, white cape, cyan rune lines, three orbiting shards" },
    }
}

/// `aegis`, `velocity`..., or a number 0..6 (the brand's place in `BRANDS`).
pub fn parse(s: &str) -> Option<usize> {
    let k = s.trim().to_ascii_lowercase();
    if let Ok(n) = k.parse::<usize>() {
        return (n < 7).then_some(n);
    }
    BRANDS.iter().position(|(name, ..)| name.to_ascii_lowercase().starts_with(&k) && !k.is_empty())
}

const RUNE: V3 = [0.30, 0.90, 1.0];

/// A box of `size` standing with its centre at `c`.
fn b(m: &mut Mesh, c: V3, size: V3, col: V3) {
    m.cuboid(c, size, col);
}

/// The shared body: shoes in the accessory colour, the charcoal bell, trim bands in the secondary colour, and a visor slit.
fn body(m: &mut Mesh, s: &RepStyle) {
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 5.0, 2.0, 1.5], [6.0, 4.0, 11.0], s.accessory); // shoes: the accessory colour
    }
    b(m, [0.0, 25.0, 0.0], [18.0, 42.0, 14.0], BLACK);
    b(m, [0.0, 7.0, 0.0], [19.4, 3.0, 15.4], s.secondary); // belt band
    b(m, [0.0, 45.4, 0.0], [19.4, 2.4, 15.4], s.secondary); // shoulder band
    b(m, [0.0, 38.0, 7.3], [14.0, 5.0, 1.0], DARK); // visor frame
}

/// The visor glass in the maker's glow: a slit, as the Quiet Detail wears.
fn slit(m: &mut Mesh, col: V3, w: f32) {
    b(m, [0.0, 38.0, 7.9], [w, 2.4, 0.6], glow(col));
}

/// A rectangle of dots (a die face, a dot array, rivets).
fn dots(m: &mut Mesh, c: V3, nx: usize, nz: usize, gap: f32, size: f32, col: V3) {
    for i in 0..nx {
        for j in 0..nz {
            let (x, y) = (c[0] + (i as f32 - (nx as f32 - 1.0) * 0.5) * gap, c[1] + (j as f32 - (nz as f32 - 1.0) * 0.5) * gap);
            b(m, [x, y, c[2]], [size, size, 0.5], col);
        }
    }
}

/// One rep, by `scenery::BRANDS` id (0..7).
pub fn build_rep(brand: usize) -> Mesh {
    let s = style(brand);
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    body(&mut m, &s);
    let (p, sec, acc) = (s.primary, s.secondary, s.accessory);
    match s.brand {
        // Farsight: the sniper. A white and cyan suit with a red fin and a long scope.
        0 => {
            slit(&mut m, p, 6.0); // a short slit: the monocle does the looking
            let lens = [-4.5, 38.0, 8.0];
            for k in 0..10 {
                let a = k as f32 * std::f32::consts::TAU / 10.0;
                b(&mut m, [lens[0] + a.cos() * 4.2, lens[1] + a.sin() * 4.2, lens[2]], [1.3, 1.3, 1.0], scale(p, 0.9)); // the ring
            }
            b(&mut m, [lens[0], lens[1], lens[2] - 0.2], [5.0, 5.0, 0.8], glow(p)); // the lens
            b(&mut m, [lens[0], lens[1], lens[2] + 0.4], [1.8, 1.8, 0.8], [0.9, 0.97, 1.0]);
            b(&mut m, [0.0, 49.0, -3.0], [1.4, 9.0, 8.0], acc); // the head fin
            b(&mut m, [0.0, 55.0, -5.0], [1.2, 5.0, 4.0], acc);
            b(&mut m, [0.0, 47.8, 0.0], [17.0, 1.2, 13.0], sec); // a white cap
            for sx in [-1.0f32, 1.0] {
                b(&mut m, [sx * 9.7, 38.0, 0.0], [0.8, 9.0, 12.0], sec); // white shoulder stripes
                b(&mut m, [sx * 9.7, 31.0, 0.0], [0.8, 3.0, 12.0], p);
            }
            for k in 0..3 {
                b(&mut m, [0.0, 26.0, 7.3], [2.0 + 5.0 * k as f32, 2.0 + 5.0 * k as f32, 0.4 + 0.1 * k as f32], if k % 2 == 0 { p } else { sec }); // concentric rings on the chest (stacked squares)
            }
            b(&mut m, [0.0, 21.0, 7.4], [4.0, 1.6, 0.5], acc); // the tie plate: a red bar
            b(&mut m, [4.0, 30.0, -9.0], [2.4, 40.0, 2.4], sec); // the scope tube on the back
            for y in [14.0f32, 28.0, 42.0] {
                b(&mut m, [4.0, y, -9.0], [3.2, 2.0, 3.2], p);
            }
            b(&mut m, [4.0, 51.5, -9.0], [3.6, 3.0, 3.6], acc);
        }
        // Aegis: the operator. Olive and steel, hazard amber, plate carrier, a low railed helmet.
        1 => {
            slit(&mut m, p, 11.0);
            m.frustum([0.0, 46.6, 0.0], [9.6, 7.6], [8.0, 6.2], 5.0, 0.0, sec); // helmet
            b(&mut m, [0.0, 52.2, 0.0], [3.0, 1.0, 11.0], DARK); // top rail
            b(&mut m, [0.0, 49.6, 7.4], [8.0, 2.2, 1.4], DARK); // night-vision mount
            b(&mut m, [0.0, 49.6, 8.4], [4.0, 1.6, 0.8], glow(p));
            for sx in [-1.0f32, 1.0] {
                b(&mut m, [sx * 11.4, 43.0, 0.0], [5.0, 3.4, 12.0], p); // shoulder plates
                b(&mut m, [sx * 11.4, 40.6, 0.0], [5.0, 1.4, 12.0], sec);
            }
            b(&mut m, [0.0, 30.0, 7.4], [15.0, 15.0, 1.0], sec); // plate carrier
            dots(&mut m, [0.0, 33.0, 7.95], 3, 2, 4.2, 2.6, scale(p, 0.8)); // hex-grid plates
            for sx in [-4.5f32, 0.0, 4.5] {
                b(&mut m, [sx, 24.0, 8.0], [3.6, 3.4, 1.4], DARK); // pouches
            }
            b(&mut m, [0.0, 21.0, 7.6], [7.0, 1.4, 0.5], acc); // the tie plate: an amber stencil bar
            for k in 0..9 {
                b(&mut m, [-8.0 + k as f32 * 2.0, 7.0, 7.8], [1.2, 3.1, 0.5], if k % 2 == 0 { acc } else { BLACK }); // hazard stencil on the belt band
            }
            b(&mut m, [-6.0, 55.0, -5.0], [0.8, 12.0, 0.8], DARK); // radio antenna
            b(&mut m, [-6.0, 61.4, -5.0], [1.6, 1.0, 1.6], acc);
        }
        // Shadow Systems: the warlock. Tall pointed hat, moss cloak, a floating orb.
        2 => {
            for sx in [-1.0f32, 1.0] {
                b(&mut m, [sx * 3.2, 38.0, 7.9], [2.6, 2.6, 0.6], glow(p)); // two rune eyes instead of a slit
            }
            b(&mut m, [0.0, 47.0, 0.0], [27.0, 1.2, 22.0], p); // brim
            m.frustum([0.0, 47.6, 0.0], [8.0, 6.5], [1.5, 1.5], 22.0, 0.0, p); // the cone
            b(&mut m, [0.0, 49.5, 0.0], [16.4, 2.2, 13.4], acc); // bone band
            b(&mut m, [2.5, 71.0, 0.0], [3.0, 3.5, 3.0], p); // the bent tip
            b(&mut m, [0.0, 26.0, -8.2], [24.0, 40.0, 1.6], scale(sec, 0.22)); // the cloak: black-green, still a man in black
            for k in 0..4 {
                b(&mut m, [-9.0 + k as f32 * 6.0, 28.0, -9.1], [2.2, 34.0, 0.6], if k % 2 == 0 { scale(p, 0.8) } else { sec }); // violet and moss stripes
            }
            for sx in [-1.0f32, 1.0] {
                b(&mut m, [sx * 11.0, 44.0, -3.0], [3.0, 8.0, 8.0], scale(sec, 0.6)); // the high collar
            }
            b(&mut m, [0.0, 23.0, 7.4], [5.0, 5.0, 0.5], acc); // the tie plate: a bone rune square
            b(&mut m, [0.0, 23.0, 7.8], [2.4, 2.4, 0.4], p);
            let orb = [15.0, 42.0, 5.0];
            b(&mut m, orb, [5.0, 5.0, 5.0], glow(p)); // the familiar
            for k in 0..8 {
                let a = k as f32 * std::f32::consts::TAU / 8.0;
                b(&mut m, [orb[0] + a.cos() * 5.5, orb[1], orb[2] + a.sin() * 5.5], [1.4, 1.0, 1.4], acc); // its bone ring
            }
        }
        // Velocity Works: the marshal. Wide-brim hat, bolo tie, star, spurs.
        3 => {
            slit(&mut m, p, 12.0);
            b(&mut m, [0.0, 47.0, 0.0], [32.0, 1.2, 26.0], sec); // the wide brim
            m.frustum([0.0, 47.6, 0.0], [7.5, 6.0], [6.0, 5.0], 9.0, 0.0, sec); // the crown
            b(&mut m, [0.0, 50.0, 0.0], [15.4, 2.2, 12.4], p); // orange hat band
            b(&mut m, [0.0, 30.0, 7.5], [6.0, 6.0, 0.8], acc); // the bolo: a silver disc
            b(&mut m, [0.0, 30.0, 8.0], [3.2, 3.2, 0.6], p);
            for sx in [-1.2f32, 1.2] {
                b(&mut m, [sx, 24.0, 7.6], [0.7, 8.0, 0.5], acc); // its cords
            }
            b(&mut m, [-6.0, 36.0, 7.6], [4.0, 1.2, 0.6], acc); // a star badge: a plus
            b(&mut m, [-6.0, 36.0, 7.6], [1.2, 4.0, 0.6], acc);
            b(&mut m, [-6.0, 36.0, 8.0], [1.6, 1.6, 0.5], p);
            for k in 0..9 {
                b(&mut m, [-8.0 + k as f32 * 2.0, 42.0, 7.6], [0.7, 3.0, 0.5], sec); // fringe on the chest yoke
            }
            b(&mut m, [0.0, 41.4, 7.6], [18.0, 0.9, 0.6], p);
            for sx in [-1.0f32, 1.0] {
                b(&mut m, [sx * 5.0, 3.0, -6.0], [1.0, 3.4, 3.4], acc); // spurs
            }
        }
        // Keeneye: the croupier. A stepped deco hat with a radar dish, brass trim, a die for a tie pin.
        4 => {
            slit(&mut m, p, 11.0);
            b(&mut m, [0.0, 47.0, 0.0], [22.0, 1.2, 18.0], sec);
            for (k, (w, d)) in [(16.0f32, 12.0f32), (12.0, 9.0), (8.0, 6.0)].iter().enumerate() {
                b(&mut m, [0.0, 49.5 + k as f32 * 3.2, 0.0], [*w, 3.0, *d], if k % 2 == 0 { BLACK } else { sec });
            }
            b(&mut m, [0.0, 57.5, 0.0], [1.2, 5.0, 1.2], sec); // the stem
            b(&mut m, [0.0, 60.5, 0.0], [11.0, 1.0, 11.0], acc); // the radar dish
            b(&mut m, [0.0, 61.3, 0.0], [4.0, 0.8, 4.0], glow(p));
            b(&mut m, [0.0, 62.2, 4.5], [1.0, 2.0, 1.0], sec);
            for sx in [-1.0f32, 1.0] {
                b(&mut m, [sx * 10.6, 43.0, 0.0], [3.4, 2.4, 11.0], sec); // stepped deco shoulders
                b(&mut m, [sx * 11.6, 45.0, 0.0], [2.0, 2.0, 11.0], sec);
            }
            b(&mut m, [0.0, 23.0, 7.4], [5.6, 5.6, 1.0], acc); // the tie pin: a die
            dots(&mut m, [0.0, 23.0, 7.95], 2, 2, 2.4, 1.0, [0.8, 0.1, 0.1]);
            b(&mut m, [0.0, 23.0, 7.95], [1.0, 1.0, 0.5], [0.8, 0.1, 0.1]);
            dots(&mut m, [0.0, 31.0, 7.4], 4, 4, 3.0, 1.1, scale(p, 0.85)); // a dot array on the chest
            for (sx, yaw) in [(-1.0f32, 0.5f32), (1.0, -0.4)] {
                m.cuboid_yaw([sx * 14.5, 28.0 + sx * 3.0, 4.0], [4.6, 4.6, 4.6], yaw, acc); // dice floating at his sides
                m.cuboid_yaw([sx * 14.5, 30.4 + sx * 3.0, 4.0], [1.2, 0.4, 1.2], yaw, [0.8, 0.1, 0.1]);
            }
        }
        // Prime Circuits: the foreman. Hard hat, hi-vis vest, hazard belt, tool belt.
        5 => {
            slit(&mut m, [1.0, 0.95, 0.8], 11.0);
            m.frustum([0.0, 46.6, 0.0], [10.0, 8.0], [7.6, 6.2], 6.0, 0.0, p); // the hard hat
            b(&mut m, [0.0, 53.2, 0.0], [2.4, 1.0, 10.0], scale(p, 0.8)); // ridge
            b(&mut m, [0.0, 47.8, 8.4], [15.0, 1.0, 5.0], p); // front brim
            b(&mut m, [0.0, 51.0, 8.0], [3.4, 2.4, 1.6], glow([1.0, 0.95, 0.75])); // the lamp
            for sx in [-1.0f32, 1.0] {
                b(&mut m, [sx * 3.4, 44.2, 7.6], [4.2, 2.0, 1.2], acc); // goggles pushed up
            }
            b(&mut m, [0.0, 30.0, 7.4], [17.0, 19.0, 1.0], p); // the vest
            for sx in [-4.2f32, 4.2] {
                b(&mut m, [sx, 30.0, 7.95], [1.6, 19.0, 0.5], acc); // reflective stripes
            }
            b(&mut m, [0.0, 21.0, 8.0], [17.0, 1.4, 0.5], acc);
            b(&mut m, [0.0, 38.0, 8.0], [17.0, 1.4, 0.5], acc);
            for k in 0..9 {
                b(&mut m, [-8.0 + k as f32 * 2.0, 7.0, 7.9], [2.0, 3.1, 0.5], if k % 2 == 0 { p } else { sec }); // a wide hazard belt
            }
            dots(&mut m, [0.0, 45.4, 7.8], 9, 1, 2.0, 0.9, acc); // rivets on the shoulder band
            for sx in [-1.0f32, 1.0] {
                b(&mut m, [sx * 9.8, 14.0, 1.0], [2.6, 10.0, 4.0], sec); // the tool belt hangs at the sides
                b(&mut m, [sx * 9.8, 19.6, 1.0], [1.4, 2.0, 1.4], acc);
            }
            for (x, y, w, h) in [(-6.0f32, 14.0, 5.0, 0.6), (-3.6, 16.2, 0.6, 4.4), (3.0, 12.0, 5.0, 0.6), (5.4, 14.2, 0.6, 4.4)] {
                b(&mut m, [x, y, 7.95], [w, h, 0.4], scale(sec, 1.5)); // circuit traces
            }
            b(&mut m, [0.0, 17.0, 8.0], [3.0, 3.0, 0.5], acc); // the tie plate: a white square
        }
        // Gridwork: the conductor. A gold crest, a white cape, rune lines, three orbiting shards.
        _ => {
            slit(&mut m, RUNE, 11.0);
            m.frustum([0.0, 46.6, 1.0], [4.0, 3.0], [1.0, 1.0], 11.0, 0.0, acc); // the gold crest
            b(&mut m, [0.0, 47.8, 3.4], [3.0, 3.0, 1.4], glow(RUNE)); // its gem
            for sx in [-1.0f32, 1.0] {
                b(&mut m, [sx * 4.0, 49.0, 0.0], [1.6, 6.0, 3.0], acc);
                b(&mut m, [sx * 10.8, 43.5, 0.0], [4.0, 3.0, 12.0], acc); // gold epaulettes
                b(&mut m, [sx * 9.2, 24.0, 3.0], [0.5, 30.0, 0.5], glow(RUNE)); // rune lines
            }
            b(&mut m, [0.0, 30.0, 7.4], [14.0, 0.5, 0.5], glow(RUNE));
            b(&mut m, [0.0, 26.0, 7.4], [0.5, 8.0, 0.5], glow(RUNE));
            b(&mut m, [0.0, 26.0, -8.2], [17.0, 34.0, 1.2], sec); // the cape
            b(&mut m, [0.0, 9.5, -8.2], [17.4, 2.0, 1.4], p);
            for sx in [-1.0f32, 1.0] {
                b(&mut m, [sx * 8.4, 26.0, -8.2], [1.2, 34.0, 1.4], p);
            }
            b(&mut m, [0.0, 22.0, 7.4], [4.0, 4.0, 0.6], acc); // the tie plate: a gold hex-ish square
            b(&mut m, [0.0, 22.0, 7.9], [2.0, 2.0, 0.5], p);
            for (x, y, z, yaw) in [(13.0f32, 42.0, 5.0, 0.4f32), (-13.5, 35.0, 3.0, -0.7), (12.0, 27.0, 6.0, 1.0)] {
                m.cuboid_yaw([x, y, z], [5.0, 1.0, 5.0], yaw, glow(RUNE)); // the shards
                m.cuboid_yaw([x, y, z], [3.0, 1.4, 3.0], yaw, scale(p, 0.9));
            }
        }
    }
    m
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dist(a: V3, b: V3) -> f32 {
        ((a[0] - b[0]).powi(2) + (a[1] - b[1]).powi(2) + (a[2] - b[2]).powi(2)).sqrt()
    }

    fn lum(c: V3) -> f32 {
        0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2]
    }

    fn bounds(m: &Mesh) -> ([f32; 3], [f32; 3]) {
        let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
        for v in &m.v {
            for k in 0..3 {
                lo[k] = lo[k].min(v.pos[k]);
                hi[k] = hi[k].max(v.pos[k]);
            }
        }
        (lo, hi)
    }

    #[test]
    fn seven_reps_one_per_maker_parse_by_name_or_number() {
        let brands: Vec<usize> = (0..7).map(|i| style(i).brand).collect();
        assert_eq!(brands, vec![0, 1, 2, 3, 4, 5, 6]);
        for (i, (name, ..)) in BRANDS.iter().enumerate() {
            let first = name.split(' ').next().unwrap();
            assert_eq!(parse(first), Some(i), "{first}");
            assert_eq!(parse(&i.to_string()), Some(i));
        }
        assert_eq!(parse("aegis"), Some(1));
        assert_eq!(parse("7"), None);
        assert_eq!(parse(""), None);
        assert_eq!(parse("nobody"), None);
        let classes: std::collections::HashSet<_> = (0..7).map(|i| style(i).class).collect();
        assert_eq!(classes.len(), 7, "seven distinct classes");
    }

    #[test]
    fn every_rep_is_a_clean_cheap_figure_standing_on_the_floor() {
        for i in 0..7 {
            let m = build_rep(i);
            let (lo, hi) = bounds(&m);
            assert_eq!(m.v.len() % 3, 0);
            assert!(m.v.iter().all(|v| v.pos.iter().chain(v.normal.iter()).chain(v.color.iter()).all(|c| c.is_finite())), "{}", style(i).class);
            assert!(m.v.len() < 12_000, "{}: {} vertices", style(i).class, m.v.len());
            assert!(lo[1].abs() < 0.01, "{} stands on y = 0, not {}", style(i).class, lo[1]);
            assert!(hi[1] > 50.0 && hi[1] < 75.0, "{} is {} tall: taller than Frank's 42, still a person-sized prop", style(i).class, hi[1]);
            assert!(hi[0].max(-lo[0]) < 22.0 && hi[2].max(-lo[2]) < 14.0, "{} fits a counter spot: x {:?} z {:?}", style(i).class, (lo[0], hi[0]), (lo[2], hi[2]));
        }
    }

    #[test]
    fn they_are_men_in_black_with_a_glowing_visor() {
        for i in 0..7 {
            let m = build_rep(i);
            // by surface area, not vertex count: many small trim boxes would otherwise outweigh the big black bell
            let (mut black, mut all) = (0.0f32, 0.0f32);
            for t in m.v.chunks(3) {
                let (a, b, c) = (t[0].pos, t[1].pos, t[2].pos);
                let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
                let w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
                let cr = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
                let area = 0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
                all += area;
                if lum(t[0].color) < 0.12 {
                    black += area;
                }
            }
            assert!(black / all > 0.3, "{}: only {:.0} percent of its surface is black", style(i).class, black / all * 100.0);
            assert!(m.v.iter().any(|v| v.color.iter().cloned().fold(0.0, f32::max) > 1.0), "{} has no glow (the visor)", style(i).class);
        }
    }

    #[test]
    fn each_is_colour_coded_to_their_own_maker_and_no_other() {
        let prims: Vec<V3> = BRANDS.iter().map(|b| b.1).collect();
        for i in 0..7 {
            let m = build_rep(i);
            // count the vertices that are near each maker's wall-ad colour (also counting their glowing form)
            let mut counts = [0usize; 7];
            for v in &m.v {
                let c = v.color;
                let mx = c[0].max(c[1]).max(c[2]).max(0.01);
                let c = if mx > 1.0 { [c[0] / mx, c[1] / mx, c[2] / mx] } else { c };
                for (k, p) in prims.iter().enumerate() {
                    let pm = p[0].max(p[1]).max(p[2]);
                    let n = [p[0] / pm, p[1] / pm, p[2] / pm];
                    let cn = [c[0] / c[0].max(c[1]).max(c[2]).max(0.01), c[1] / c[0].max(c[1]).max(c[2]).max(0.01), c[2] / c[0].max(c[1]).max(c[2]).max(0.01)];
                    if lum(v.color.map(|x| x.min(1.0))) > 0.25 && dist(cn, n) < 0.18 {
                        counts[k] += 1;
                    }
                }
            }
            let best = (0..7).max_by_key(|k| counts[*k]).unwrap();
            // Farsight's cyan and Gridwork's cyan rune glow share a hue; each still has its own maker's colour in front
            assert!(counts[i] > 0, "{} carries no {} at all: {counts:?}", style(i).class, BRANDS[i].0);
            assert!(best == i || (i == 6 && best == 0) || (i == 0 && best == 6), "{}: the most present maker colour is {} not {}: {counts:?}", style(i).class, BRANDS[best].0, BRANDS[i].0);
        }
    }

    #[test]
    fn the_three_colour_schemes_are_all_different_from_each_other() {
        for a in 0..7 {
            for c in (a + 1)..7 {
                let (x, y) = (style(a), style(c));
                assert!(dist(x.primary, y.primary) > 0.2, "{} vs {} primary", x.class, y.class);
                assert!(dist(x.accessory, y.accessory) > 0.05 || dist(x.secondary, y.secondary) > 0.25, "{} vs {}: the accessory colours must tell them apart", x.class, y.class);
                let (sx, sy) = ([x.primary, x.secondary, x.accessory], [y.primary, y.secondary, y.accessory]);
                let same = sx.iter().zip(&sy).filter(|(p, q)| dist(**p, **q) < 0.15).count();
                assert!(same < 2, "{} vs {} share two of three colours", x.class, y.class);
            }
        }
    }

    #[test]
    fn the_silhouettes_differ_too_so_they_read_in_black_and_white() {
        let sig: Vec<[f32; 4]> = (0..7)
            .map(|i| {
                let (lo, hi) = bounds(&build_rep(i));
                [hi[1], hi[0].max(-lo[0]), hi[2].max(-lo[2]), build_rep(i).v.len() as f32 / 36.0]
            })
            .collect();
        for a in 0..7 {
            for c in (a + 1)..7 {
                let tall = (sig[a][0] - sig[c][0]).abs() > 1.5;
                let wide = (sig[a][1] - sig[c][1]).abs() > 1.5 || (sig[a][2] - sig[c][2]).abs() > 1.5;
                let boxes = (sig[a][3] - sig[c][3]).abs() > 6.0;
                assert!(tall || wide, "{} and {} share a silhouette ({:?} vs {:?})", style(a).class, style(c).class, sig[a], sig[c]);
                assert!(boxes || tall || wide);
            }
        }
    }
}
