//! The makers' reps: the salespeople the makers send to the shop. They are the Quiet Detail's cousins (taller than a regular, in dark corporate
//! colours) but they are *friendly*: a wide window with two eyes and a smile instead of a narrow visor slit, a suit in a deep shade of the maker's
//! colour rather than black, a name tag with the maker's letter, a sample case at their feet, and one small, tidy piece of headgear that says which
//! maker they are, the way a trainer class or a duelist is coded to a type. No arms (they have a case, not a handshake), no hum, no hop.
//!
//! Three colours code a maker: the maker's wall-ad colour (the cap, the window frame, the name tag), a second colour (trim bands), and an accessory
//! colour (shoes, tie plate, case clasp). The brand numbers are `scenery::BRANDS`, so a rep's colour is the colour of that maker's advert on the shop
//! wall. Drama belongs to the bots (the makers' body kits); the reps are deliberately understated.
//! Standing on y = 0, facing +Z, about 50 to 55 units tall (Frank is 42).

use crate::scenery::{glow, glyph_rows, scale, Mesh, BRANDS};

type V3 = [f32; 3];

const GLASS: V3 = [0.82, 0.91, 0.96];
const EYE: V3 = [0.10, 0.12, 0.18];

/// One rep's look, as data: the three colours that code the maker, and what to look for.
#[derive(Clone, Copy, Debug)]
pub struct RepStyle {
    /// Index into `scenery::BRANDS` (0 Farsight, 1 Aegis, 2 Shadow, 3 Velocity, 4 Keeneye, 5 Prime, 6 Gridwork).
    pub brand: usize,
    /// The trainer-class name of the figure.
    pub class: &'static str,
    /// The maker's colour: the cap, the window frame, the name tag letter, the case.
    pub primary: V3,
    /// The second colour: trim bands.
    pub secondary: V3,
    /// The accessory colour: shoes, tie plate, case clasp.
    pub accessory: V3,
    /// The suit: a deep shade of the maker's colour (never black).
    pub suit: V3,
    /// What to look for.
    pub tell: &'static str,
}

pub fn style(brand: usize) -> RepStyle {
    let b = brand % 7;
    let p = BRANDS[b].1;
    let suit = scale(p, 0.42);
    match b {
        0 => RepStyle { brand: 0, class: "Spotter", primary: p, secondary: [0.92, 0.94, 0.97], accessory: [0.85, 0.20, 0.22], suit, tell: "a white visor cap with a lens badge and a small red fin; a red lens tie pin" },
        1 => RepStyle { brand: 1, class: "Knight-errant", primary: p, secondary: [0.86, 0.88, 0.93], accessory: [0.95, 0.78, 0.22], suit, tell: "a steel skullcap with a gold rim and a small gold plume; a shield tie pin (the bots wear the full armour)" },
        2 => RepStyle { brand: 2, class: "Warlock", primary: p, secondary: [0.30, 0.45, 0.22], accessory: [0.90, 0.86, 0.74], suit, tell: "a short pointed violet cap with a bone band; a rune tie pin" },
        3 => RepStyle { brand: 3, class: "Marshal", primary: p, secondary: [0.62, 0.42, 0.22], accessory: [0.75, 0.78, 0.82], suit, tell: "a modest-brim tan hat with an orange band; a silver bolo tie pin" },
        4 => RepStyle { brand: 4, class: "Croupier", primary: p, secondary: [0.80, 0.62, 0.25], accessory: [0.95, 0.94, 0.88], suit, tell: "a brass-rimmed pillbox cap with a green gem; a die for a tie pin" },
        5 => RepStyle { brand: 5, class: "Foreman", primary: p, secondary: [0.20, 0.20, 0.22], accessory: [0.95, 0.95, 0.95], suit, tell: "a low yellow hard hat with a small lamp; a reflective-bar tie pin" },
        _ => RepStyle { brand: 6, class: "Conductor", primary: p, secondary: [0.95, 0.95, 0.97], accessory: [0.62, 0.94, 0.98], suit, tell: "a red cap with a small pale-cyan crystal crest; a thin rune line at the belt" },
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
const CARD: V3 = [0.95, 0.95, 0.92];
const TOP: f32 = 42.2; // the top of the shoulder band: where headgear sits

/// A box of `size` standing with its centre at `c`.
fn b(m: &mut Mesh, c: V3, size: V3, col: V3) {
    m.cuboid(c, size, col);
}

/// The shared body: shoes in the accessory colour, the suit (a deep shade of the maker's colour), trim bands, a friendly window with two eyes and a
/// smile in a frame of the maker's colour, a name tag with the maker's letter, and a sample case at the feet.
fn body(m: &mut Mesh, s: &RepStyle) {
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 5.5, 2.0, 1.5], [6.5, 4.0, 11.0], s.accessory); // shoes
    }
    b(m, [0.0, 23.0, 0.0], [20.0, 38.0, 15.0], s.suit);
    b(m, [0.0, 7.0, 0.0], [21.4, 3.0, 16.4], s.secondary); // belt band
    b(m, [0.0, 41.0, 0.0], [21.4, 2.4, 16.4], s.secondary); // shoulder band
    // the window: wide, with a smile (the style guide: a wide window is friendly, a slit is not)
    b(m, [0.0, 31.5, 7.8], [17.0, 12.5, 1.0], s.primary); // frame in the maker's colour
    b(m, [0.0, 31.5, 8.3], [15.0, 10.5, 0.6], GLASS);
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 3.4, 33.2, 8.8], [2.2, 3.4, 0.5], EYE);
        b(m, [sx * 3.4 + 0.5, 34.2, 9.1], [0.8, 0.8, 0.4], [1.0, 1.0, 1.0]); // a spark in each eye
    }
    for k in 0..5 {
        let x = -3.6 + k as f32 * 1.8;
        b(m, [x, 28.6 + (x.abs() / 3.6) * 0.9, 8.8], [1.4, 0.8, 0.5], EYE); // the smile
    }
    // the name tag: a white card with the maker's block letter
    b(m, [-5.8, 20.5, 7.8], [7.4, 9.6, 0.5], CARD);
    let rows = glyph_rows(BRANDS[s.brand % 7].3);
    for (r, bits) in rows.iter().enumerate() {
        for col in 0..5 {
            if bits & (1 << (4 - col)) != 0 {
                b(m, [-5.8 + (col as f32 - 2.0) * 0.85, 20.5 + (3.0 - r as f32) * 0.95, 8.2], [0.8, 0.9, 0.4], scale(s.primary, 0.75));
            }
        }
    }
    // the sample case at their feet (they have a case, not a handshake)
    b(m, [15.5, 4.0, 1.0], [10.0, 8.0, 3.4], s.primary);
    b(m, [15.5, 4.0, 1.0], [10.2, 1.2, 3.6], s.secondary);
    b(m, [15.5, 9.0, 1.0], [4.0, 1.4, 1.0], scale(s.secondary, 0.6)); // handle
    b(m, [15.5, 5.2, 2.9], [1.8, 1.4, 0.5], s.accessory); // clasp
}

/// One rep, by `scenery::BRANDS` id (0..7).
pub fn build_rep(brand: usize) -> Mesh {
    let s = style(brand);
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    body(&mut m, &s);
    let (p, sec, acc) = (s.primary, s.secondary, s.accessory);
    let tie = [3.8f32, 20.5, 7.9];
    match s.brand {
        // Farsight: a clean white visor cap with a lens badge and a small red fin.
        0 => {
            b(&mut m, [0.0, TOP + 1.5, 0.0], [18.0, 3.0, 13.6], sec);
            b(&mut m, [0.0, TOP + 0.7, 8.0], [14.0, 0.8, 5.0], p); // the peak
            b(&mut m, [0.0, TOP + 2.0, 6.9], [3.4, 3.0, 0.5], glow(p)); // the lens badge
            b(&mut m, [0.0, TOP + 6.0, -3.0], [1.2, 6.0, 5.0], acc); // the fin
            b(&mut m, [tie[0], tie[1], tie[2]], [3.2, 3.2, 0.5], acc); // a red lens tie pin
            b(&mut m, [tie[0], tie[1], tie[2] + 0.3], [1.2, 1.2, 0.4], [1.0, 1.0, 1.0]);
        }
        // Aegis: a steel skullcap with a gold rim and a small plume; a shield tie pin (the bots wear the whole armour).
        1 => {
            m.frustum([0.0, TOP, 0.0], [9.0, 7.0], [7.4, 5.8], 4.0, 0.0, sec);
            b(&mut m, [0.0, TOP + 0.6, 0.0], [19.2, 1.2, 14.8], acc); // the gold rim
            b(&mut m, [0.0, TOP + 5.2, -1.0], [2.0, 2.4, 2.0], acc); // the plume
            b(&mut m, [0.0, TOP + 7.0, -2.2], [2.0, 2.0, 2.0], acc);
            b(&mut m, [tie[0], tie[1] + 0.6, tie[2]], [4.4, 2.2, 0.5], acc); // the shield pin: a taper of boxes
            b(&mut m, [tie[0], tie[1] - 0.8, tie[2]], [3.4, 1.0, 0.5], acc);
            b(&mut m, [tie[0], tie[1] - 1.7, tie[2]], [1.6, 0.9, 0.5], acc);
            b(&mut m, [tie[0], tie[1] + 0.2, tie[2] + 0.3], [2.4, 2.2, 0.4], p);
        }
        // Shadow Systems: a short pointed cap in violet with a bone band.
        2 => {
            b(&mut m, [0.0, TOP + 0.5, 0.0], [17.0, 0.9, 13.6], p); // a tiny brim
            m.frustum([0.0, TOP + 0.9, 0.0], [6.2, 5.0], [0.9, 0.9], 10.0, 0.0, p);
            b(&mut m, [0.0, TOP + 2.2, 0.0], [12.6, 1.6, 10.2], acc); // the bone band
            b(&mut m, [1.2, TOP + 11.2, 0.0], [1.8, 1.8, 1.8], p); // the tip, a little bent
            b(&mut m, [tie[0], tie[1], tie[2]], [3.8, 3.8, 0.5], acc); // a rune pin
            b(&mut m, [tie[0], tie[1], tie[2] + 0.3], [1.8, 1.8, 0.4], p);
        }
        // Velocity Works: a modest-brim tan hat with an orange band.
        3 => {
            b(&mut m, [0.0, TOP + 0.5, 0.0], [26.0, 0.9, 20.0], sec); // the brim
            m.frustum([0.0, TOP + 0.9, 0.0], [6.8, 5.4], [5.6, 4.6], 5.5, 0.0, sec);
            b(&mut m, [0.0, TOP + 2.3, 0.0], [14.0, 1.6, 11.4], p); // the band
            b(&mut m, [tie[0], tie[1], tie[2]], [4.4, 4.4, 0.5], acc); // a silver bolo pin
            b(&mut m, [tie[0], tie[1], tie[2] + 0.3], [2.2, 2.2, 0.4], p);
        }
        // Keeneye Sensing: a brass-rimmed pillbox cap with a green gem; a die for a tie pin.
        4 => {
            b(&mut m, [0.0, TOP + 0.5, 0.0], [18.0, 0.9, 14.0], sec); // the brass rim
            b(&mut m, [0.0, TOP + 2.2, 0.0], [15.0, 2.6, 11.0], [0.14, 0.14, 0.17]);
            b(&mut m, [0.0, TOP + 4.4, 0.0], [10.0, 1.8, 7.5], sec); // a step on top
            b(&mut m, [0.0, TOP + 2.2, 5.7], [2.0, 1.4, 0.6], glow(p)); // the gem
            b(&mut m, [tie[0], tie[1], tie[2]], [4.4, 4.4, 0.5], acc); // the die
            for (dx, dy) in [(-1.2f32, 1.2f32), (1.2, 1.2), (0.0, 0.0), (-1.2, -1.2), (1.2, -1.2)] {
                b(&mut m, [tie[0] + dx, tie[1] + dy, tie[2] + 0.3], [0.8, 0.8, 0.4], [0.8, 0.1, 0.1]);
            }
        }
        // Prime Circuits: a low yellow hard hat with a small lamp.
        5 => {
            m.frustum([0.0, TOP, 0.0], [9.4, 7.6], [7.4, 6.0], 4.5, 0.0, p);
            b(&mut m, [0.0, TOP + 0.5, 8.0], [15.0, 0.9, 4.5], p); // the front brim
            b(&mut m, [0.0, TOP + 2.8, 7.4], [2.6, 1.8, 1.2], glow([1.0, 0.95, 0.75])); // the lamp
            b(&mut m, [0.0, TOP + 4.9, 0.0], [2.2, 0.9, 9.0], scale(p, 0.8)); // the ridge
            b(&mut m, [tie[0], tie[1], tie[2]], [4.4, 2.0, 0.5], acc); // a reflective bar
            b(&mut m, [tie[0], tie[1], tie[2] + 0.3], [4.4, 0.7, 0.4], p);
        }
        // Gridwork Distribution: a red cap with a small crystal crest and a cyan gem; a rune line at the belt.
        _ => {
            b(&mut m, [0.0, TOP + 1.0, 0.0], [18.0, 2.0, 13.6], p);
            m.frustum([0.0, TOP + 2.0, 0.5], [3.4, 2.6], [0.8, 0.8], 8.0, 0.0, acc); // the crystal crest
            b(&mut m, [0.0, TOP + 3.0, 3.6], [2.0, 2.0, 1.0], glow(RUNE)); // the gem
            b(&mut m, [0.0, 9.0, 7.9], [19.0, 0.5, 0.5], glow(RUNE)); // a rune line at the belt
            b(&mut m, [tie[0], tie[1], tie[2]], [3.8, 3.8, 0.5], acc); // a gold pin
            b(&mut m, [tie[0], tie[1], tie[2] + 0.3], [1.8, 1.8, 0.4], p);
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

    fn area_of(m: &Mesh, pick: impl Fn(V3) -> bool) -> (f32, f32) {
        let (mut hit, mut all) = (0.0f32, 0.0f32);
        for t in m.v.chunks(3) {
            let (a, b, c) = (t[0].pos, t[1].pos, t[2].pos);
            let u = [b[0] - a[0], b[1] - a[1], b[2] - a[2]];
            let w = [c[0] - a[0], c[1] - a[1], c[2] - a[2]];
            let cr = [u[1] * w[2] - u[2] * w[1], u[2] * w[0] - u[0] * w[2], u[0] * w[1] - u[1] * w[0]];
            let area = 0.5 * (cr[0] * cr[0] + cr[1] * cr[1] + cr[2] * cr[2]).sqrt();
            all += area;
            if pick(t[0].color) {
                hit += area;
            }
        }
        (hit, all)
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
    fn every_rep_is_a_clean_cheap_figure_standing_on_the_floor_not_towering() {
        for i in 0..7 {
            let m = build_rep(i);
            let (lo, hi) = bounds(&m);
            assert_eq!(m.v.len() % 3, 0);
            assert!(m.v.iter().all(|v| v.pos.iter().chain(v.normal.iter()).chain(v.color.iter()).all(|c| c.is_finite())), "{}", style(i).class);
            assert!(m.v.len() < 12_000, "{}: {} vertices", style(i).class, m.v.len());
            assert!(lo[1].abs() < 0.01, "{} stands on y = 0, not {}", style(i).class, lo[1]);
            assert!(hi[1] > 46.0 && hi[1] < 58.0, "{} is {} tall: a little taller than Frank (42), nothing like a looming figure", style(i).class, hi[1]);
            assert!(hi[0].max(-lo[0]) < 24.0 && hi[2].max(-lo[2]) < 14.0, "{} fits a counter spot: x {:?} z {:?}", style(i).class, (lo[0], hi[0]), (lo[2], hi[2]));
        }
    }

    /// The brief: salespeople, not mobsters. A wide window with eyes and a smile, a suit in the maker's colour (never black), a name tag, a case.
    #[test]
    fn they_read_as_friendly_salespeople_not_heavies() {
        for i in 0..7 {
            let (s, m) = (style(i), build_rep(i));
            // the suit is a deep shade of the maker's colour, not black
            assert!(lum(s.suit) > 0.08, "{}: the suit is nearly black ({:?})", s.class, s.suit);
            let (suit_area, all) = area_of(&m, |c| dist(c, s.suit) < 0.02);
            assert!(suit_area / all > 0.3, "{}: only {:.0} percent of it is suit", s.class, suit_area / all * 100.0);
            let (black_area, _) = area_of(&m, |c| lum(c) < 0.06);
            assert!(black_area / all < 0.12, "{}: {:.0} percent near-black reads as menacing", s.class, black_area / all * 100.0);
            // a wide window, not a slit
            let xs: Vec<f32> = m.v.iter().filter(|v| dist(v.color, GLASS) < 0.01 && v.pos[2] > 7.0).map(|v| v.pos[0]).collect();
            let (gx0, gx1) = (xs.iter().cloned().fold(f32::MAX, f32::min), xs.iter().cloned().fold(f32::MIN, f32::max));
            assert!(gx1 - gx0 > 13.0, "{}: the window is {} wide", s.class, gx1 - gx0);
            // two eyes and a smile behind it
            let eye_boxes = m.v.iter().filter(|v| dist(v.color, EYE) < 0.01).count() / 36;
            assert!(eye_boxes >= 7, "{}: {eye_boxes} eye and smile boxes", s.class);
            // a name tag with the maker's letter
            assert!(m.v.iter().any(|v| dist(v.color, CARD) < 0.01), "{} has no name tag", s.class);
            let glyph = m.v.iter().filter(|v| dist(v.color, scale(s.primary, 0.75)) < 0.01 && v.pos[1] > 14.0 && v.pos[1] < 27.0 && v.pos[0] < 0.0).count() / 36;
            assert!(glyph >= 8, "{}: the letter on the tag is {glyph} boxes", s.class);
            // a sample case at the feet, in the maker's colour
            assert!(m.v.iter().any(|v| v.pos[0] > 12.0 && v.pos[1] < 9.0 && dist(v.color, s.primary) < 0.01), "{} has no case", s.class);
        }
    }

    #[test]
    fn each_is_colour_coded_to_their_own_maker_and_no_other() {
        let prims: Vec<V3> = BRANDS.iter().map(|b| b.1).collect();
        for i in 0..7 {
            let m = build_rep(i);
            let mut counts = [0usize; 7];
            for v in &m.v {
                let c = v.color;
                let mx = c[0].max(c[1]).max(c[2]).max(0.01);
                let cn = [c[0] / mx, c[1] / mx, c[2] / mx];
                for (k, p) in prims.iter().enumerate() {
                    let pm = p[0].max(p[1]).max(p[2]);
                    let n = [p[0] / pm, p[1] / pm, p[2] / pm];
                    if dist(cn, n) < 0.18 {
                        counts[k] += 1;
                    }
                }
            }
            let best = (0..7).max_by_key(|k| counts[*k]).unwrap();
            assert!(counts[i] > 0, "{} carries no {} at all: {counts:?}", style(i).class, BRANDS[i].0);
            // the suit is the maker's hue, so the maker's own colour is the most present (Farsight's and Gridwork's cyan share a hue family only in the glow)
            assert!(best == i, "{}: the most present maker colour is {} not {}: {counts:?}", style(i).class, BRANDS[best].0, BRANDS[i].0);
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
    fn the_headgear_silhouettes_differ_so_they_read_in_black_and_white() {
        // the sample case sets the overall width, so compare what sits above the shoulders: the top, the width and the depth of the hat
        let sig: Vec<[f32; 3]> = (0..7)
            .map(|i| {
                let hat: Vec<_> = build_rep(i).v.into_iter().filter(|v| v.pos[1] > TOP + 0.3).collect();
                let f = |k: usize| hat.iter().map(|v| v.pos[k].abs()).fold(0.0f32, f32::max);
                [hat.iter().map(|v| v.pos[1]).fold(0.0f32, f32::max), f(0), f(2)]
            })
            .collect();
        for a in 0..7 {
            for c in (a + 1)..7 {
                let tall = (sig[a][0] - sig[c][0]).abs() > 1.0;
                let wide = (sig[a][1] - sig[c][1]).abs() > 1.0 || (sig[a][2] - sig[c][2]).abs() > 1.0;
                assert!(tall || wide, "{} and {} share a hat silhouette ({:?} vs {:?})", style(a).class, style(c).class, sig[a], sig[c]);
            }
        }
    }
}
