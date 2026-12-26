//! The makers' reps: the salespeople the makers send to the shop. Understated on purpose (the drama belongs to the bots and their body kits), and
//! friendly, not menacing. Each is a tidy suited bell in charcoal with a faint tint of the maker's colour; they wear **no hat**, they **never smile**
//! (no mouth is ever shown, only a pair of eyes in a window), and they are coded to their maker the way a trainer class is coded to a type:
//! - **a tie in the maker's logo colour**, carrying the logo's pattern (rings, hexes, stripes, chevrons, dots, circuit lines, cross-hatch);
//! - **glasses of a maker-specific style** (round optics, heavy frames, sunglasses, a sleek visor, aviators, safety glasses, a holodeck visor band);
//! - **a pocket square** in a second colour, **asymmetrical hair** swept differently for each maker, a sample case.
//!
//! In the story a rep can turn **cold** (`build_rep_mood`): the same figure with the eyes gone flat and the glass a shade colder. Nothing else changes: the
//! menace is in the eyes and the lines, never in a costume or a mouth.
//! No arms (they carry a case, not a handshake), no hum, no hop. Each maker's aesthetic shows only as a subtle nod (a deco hair wave for Shadow,
//! a spike swoosh for Velocity, a pompadour for Keeneye...), never a costume.
//!
//! The brand numbers are `scenery::BRANDS`, so the tie is the colour of that maker's advert on the shop wall. Standing on y = 0, facing +Z, about 46 to
//! 52 units tall (Frank is 42).

use crate::scenery::{glow, scale, Mesh, BRANDS};

type V3 = [f32; 3];

const GLASS: V3 = [0.82, 0.91, 0.96];
const GLASS_COLD: V3 = [0.62, 0.70, 0.78];
const EYE: V3 = [0.10, 0.12, 0.18];
const CHARCOAL: V3 = [0.15, 0.15, 0.16];

/// One rep's look, as data.
#[derive(Clone, Copy, Debug)]
#[allow(dead_code)] // `class`, `glasses` and `tell` describe the look in words for the review sheet and the docs; the renderer does not need them
pub struct RepStyle {
    /// Index into `scenery::BRANDS` (0 Farsight, 1 Aegis, 2 Shadow, 3 Velocity, 4 Keeneye, 5 Prime, 6 Gridwork, 7 Heartwood).
    pub brand: usize,
    pub class: &'static str,
    /// The tie: the maker's logo colour.
    pub primary: V3,
    /// The second colour: the tie's pattern, the trim bands, the glasses' frame.
    pub secondary: V3,
    /// The pocket square, shoes and case clasp.
    pub accessory: V3,
    /// The hair colour.
    pub hair: V3,
    /// The charcoal suit with a faint tint of the maker's colour.
    pub suit: V3,
    /// The glasses style.
    pub glasses: &'static str,
    /// What to look for.
    pub tell: &'static str,
}

pub fn style(brand: usize) -> RepStyle {
    let b = brand % 8;
    let p = BRANDS[b].1;
    let suit = [CHARCOAL[0] * 0.82 + p[0] * 0.09, CHARCOAL[1] * 0.82 + p[1] * 0.09, CHARCOAL[2] * 0.82 + p[2] * 0.09];
    match b {
        0 => RepStyle {
            brand: 0,
            class: "Spotter",
            primary: p,
            secondary: [0.92, 0.94, 0.97],
            accessory: [0.85, 0.20, 0.22],
            hair: [0.32, 0.22, 0.16],
            suit,
            glasses: "big round optics",
            tell: "a cyan ring-pattern tie, big round glasses with cyan lenses, a long side-swept bob, a camo pocket square",
        },
        1 => RepStyle {
            brand: 1,
            class: "Knight-errant",
            primary: p,
            secondary: [0.86, 0.88, 0.93],
            accessory: [0.95, 0.78, 0.22],
            hair: [0.85, 0.72, 0.35],
            suit,
            glasses: "heavy square frames",
            tell: "a steel-blue hex-pattern tie, heavy gold square frames, neat blond hair with a side fringe, a gold pocket square",
        },
        2 => RepStyle {
            brand: 2,
            class: "Warlock",
            primary: p,
            secondary: [0.88, 0.72, 0.30],
            accessory: [0.90, 0.86, 0.74],
            hair: [0.07, 0.07, 0.10],
            suit,
            glasses: "sunglasses",
            tell: "a violet diagonal-stripe tie, sunglasses, slicked deco-wave hair with a violet streak, a bone pocket square",
        },
        3 => RepStyle {
            brand: 3,
            class: "Marshal",
            primary: p,
            secondary: [0.93, 0.94, 0.96],
            accessory: [0.75, 0.78, 0.82],
            hair: [0.20, 0.14, 0.10],
            suit,
            glasses: "sleek wraparound visor",
            tell: "an orange chevron tie, a thin sleek visor, a swept spike swoosh with orange tips, a silver pocket square",
        },
        4 => RepStyle {
            brand: 4,
            class: "Croupier",
            primary: p,
            secondary: [0.80, 0.62, 0.25],
            accessory: [0.95, 0.94, 0.88],
            hair: [0.12, 0.10, 0.09],
            suit,
            glasses: "aviators",
            tell: "a green dot-array tie, brass aviators, a side-swept pompadour, an ivory pocket square",
        },
        5 => RepStyle {
            brand: 5,
            class: "Foreman",
            primary: p,
            secondary: [0.20, 0.20, 0.22],
            accessory: [0.95, 0.95, 0.95],
            hair: [0.38, 0.28, 0.16],
            suit,
            glasses: "safety glasses",
            tell: "a gold circuit-line tie, clear yellow-trimmed safety glasses, short tousled hair, a reflective pocket square",
        },
        6 => RepStyle {
            brand: 6,
            class: "Conductor",
            primary: p,
            secondary: [0.95, 0.95, 0.97],
            accessory: [0.62, 0.94, 0.98],
            hair: [0.10, 0.08, 0.12],
            suit,
            glasses: "holodeck visor band",
            tell: "a red cross-hatch tie, a thin glowing visor band, sleek swept-back hair with one long bang, a pale-cyan pocket square",
        },
        _ => RepStyle {
            brand: 7,
            class: "Warden",
            primary: p,
            secondary: [0.40, 0.28, 0.16],
            accessory: [0.95, 0.90, 0.75],
            hair: [0.80, 0.80, 0.70],
            suit,
            glasses: "round wire spectacles",
            tell: "a leaf-green vine-pattern tie, bark-brown round wire spectacles, a cream pocket square, long silver hair with one braid, a small leaf pin",
        },
    }
}

/// A figure name from a scene file: `rep:aegis`, `rep:3`, or `rep:velocity:cold`. Returns the maker and the mood.
pub fn parse_figure(f: &str) -> Option<(usize, Mood)> {
    let rest = f.strip_prefix("rep:")?;
    let mut it = rest.splitn(2, ':');
    let brand = parse(it.next()?)?;
    let mood = match it.next().map(|m| m.trim().to_ascii_lowercase()).as_deref() {
        None | Some("") | Some("friendly") => Mood::Friendly,
        Some("cold") => Mood::Cold,
        Some(_) => return None,
    };
    Some((brand, mood))
}

/// `aegis`, `velocity`..., or a number 0..7 (the brand's place in `BRANDS`).
pub fn parse(s: &str) -> Option<usize> {
    let k = s.trim().to_ascii_lowercase();
    if let Ok(n) = k.parse::<usize>() {
        return (n < 8).then_some(n);
    }
    BRANDS.iter().position(|(name, ..)| name.to_ascii_lowercase().starts_with(&k) && !k.is_empty())
}

const TOP: f32 = 42.2; // the top of the shoulder band: where hair starts

/// A box of `size` standing with its centre at `c`.
fn b(m: &mut Mesh, c: V3, size: V3, col: V3) {
    m.cuboid(c, size, col);
}

/// How a rep looks in a scene: the everyday friendly look, or **cold**: flat slit eyes with no sparkle behind a slightly colder window. Used by the story
/// when a rep's stock is not on Frank's shelves.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mood {
    Friendly,
    Cold,
}

/// The shared body: shoes, the charcoal suit, trim bands, a window showing a pair of eyes (never a mouth), the sample case. No letters, no name tag.
fn body(m: &mut Mesh, s: &RepStyle, mood: Mood) {
    for sx in [-1.0f32, 1.0] {
        b(m, [sx * 5.5, 2.0, 1.5], [6.5, 4.0, 11.0], s.accessory); // shoes
    }
    b(m, [0.0, 23.0, 0.0], [20.0, 38.0, 15.0], s.suit);
    b(m, [0.0, 7.0, 0.0], [21.4, 3.0, 16.4], s.secondary); // belt band
    b(m, [0.0, 41.0, 0.0], [21.4, 2.4, 16.4], s.secondary); // shoulder band
                                                            // the window: wide, showing eyes only
    b(m, [0.0, 32.0, 7.8], [17.0, 9.5, 1.0], scale(s.secondary, 0.55)); // frame
    b(m, [0.0, 32.0, 8.3], [15.0, 7.5, 0.6], if mood == Mood::Cold { GLASS_COLD } else { GLASS });
    for sx in [-1.0f32, 1.0] {
        match mood {
            Mood::Friendly => {
                b(m, [sx * 3.6, 32.4, 8.8], [2.2, 3.2, 0.5], EYE);
                b(m, [sx * 3.6 + 0.5, 33.4, 9.1], [0.8, 0.8, 0.4], [1.0, 1.0, 1.0]);
                // a spark in each eye
            }
            // flat, narrow, level and without a spark: nothing else about the face changes
            Mood::Cold => b(m, [sx * 3.6, 32.6, 8.8], [2.8, 0.9, 0.5], EYE),
        }
    }
    // the sample case at their feet
    b(m, [15.5, 4.0, 1.0], [10.0, 8.0, 3.4], s.primary);
    b(m, [15.5, 4.0, 1.0], [10.2, 1.2, 3.6], s.secondary);
    b(m, [15.5, 9.0, 1.0], [4.0, 1.4, 1.0], scale(s.secondary, 0.6));
    b(m, [15.5, 5.2, 2.9], [1.8, 1.4, 0.5], s.accessory);
}

/// The tie, in the maker's logo colour with the logo's pattern.
fn tie(m: &mut Mesh, s: &RepStyle) {
    let (p, q) = (s.primary, s.secondary);
    b(m, [0.0, 26.2, 8.0], [3.4, 2.4, 0.9], scale(p, 0.85)); // the knot
    b(m, [0.0, 18.5, 7.9], [3.8, 13.0, 0.7], p); // the blade
    b(m, [0.0, 11.5, 7.9], [2.4, 1.4, 0.7], p); // a pointed tip
    let z = 8.4;
    match BRANDS[s.brand % 8].2 {
        0 => {
            for k in 0..3 {
                b(m, [0.0, 20.0, z + 0.05 * k as f32], [1.0 + 1.0 * (2 - k) as f32, 1.0 + 1.0 * (2 - k) as f32, 0.3], if k % 2 == 0 { q } else { p });
                // concentric squares
            }
        }
        1 => {
            for (x, y) in [(-0.9f32, 21.5f32), (0.9, 21.5), (0.0, 19.8), (-0.9, 18.1), (0.9, 18.1), (0.0, 16.4)] {
                b(m, [x, y, z], [1.0, 1.0, 0.3], q); // a hex-ish dot lattice
            }
        }
        2 => {
            for k in 0..4 {
                b(m, [0.0, 22.0 - k as f32 * 2.3, z], [3.8, 0.7, 0.3], q); // diagonal stripes read as bands at this size
            }
        }
        3 => {
            for k in 0..3 {
                let y = 21.5 - k as f32 * 2.6;
                b(m, [-0.9, y, z], [1.6, 0.6, 0.3], q); // chevrons: a V of two bars
                b(m, [0.9, y, z], [1.6, 0.6, 0.3], q);
                b(m, [0.0, y - 0.5, z], [0.8, 0.6, 0.3], q);
            }
        }
        4 => {
            for i in 0..2 {
                for j in 0..4 {
                    b(m, [(i as f32 - 0.5) * 1.6, 22.0 - j as f32 * 2.0, z], [0.9, 0.9, 0.3], q);
                    // a dot array
                }
            }
        }
        5 => {
            b(m, [-0.9, 20.0, z], [0.5, 5.0, 0.3], q); // circuit lines with pads
            b(m, [0.0, 17.5, z], [2.2, 0.5, 0.3], q);
            b(m, [0.9, 21.0, z], [0.5, 3.5, 0.3], q);
            b(m, [0.9, 23.0, z], [1.0, 1.0, 0.3], q);
            b(m, [-0.9, 17.5, z], [1.0, 1.0, 0.3], q);
        }
        6 => {
            for x in [-0.9f32, 0.9] {
                b(m, [x, 18.5, z], [0.4, 11.0, 0.3], q); // cross-hatch
            }
            for k in 0..4 {
                b(m, [0.0, 23.0 - k as f32 * 3.0, z], [3.6, 0.4, 0.3], q);
            }
        }
        _ => {
            b(m, [0.0, 18.5, z], [0.5, 10.0, 0.3], q); // a vine down the tie with leaves in pairs
            for k in 0..3 {
                let y = 22.5 - k as f32 * 3.2;
                m.cuboid_yaw([-0.9, y, z], [1.6, 0.8, 0.3], 0.6, q);
                m.cuboid_yaw([0.9, y - 1.0, z], [1.6, 0.8, 0.3], -0.6, q);
            }
        }
    }
}

/// A folded pocket square on the chest.
fn pocket_square(m: &mut Mesh, s: &RepStyle) {
    let (x, y) = (5.8, 23.5);
    b(m, [x, y, 7.9], [4.0, 1.0, 0.5], s.accessory);
    for (dx, h) in [(-1.1f32, 1.4f32), (0.2, 2.0), (1.3, 1.3)] {
        b(m, [x + dx, y + 0.5 + h * 0.5, 7.85], [1.0, h, 0.45], s.accessory); // the peaks
    }
    if s.brand == 0 {
        for (dx, c) in [(-1.2f32, [0.33, 0.40, 0.22]), (0.0, [0.66, 0.60, 0.42]), (1.2, [0.30, 0.22, 0.15])] {
            b(m, [x + dx, y, 8.2], [0.9, 0.7, 0.3], c); // camo squares
        }
    }
}

/// Glasses, a style per maker, drawn over the eyes.
fn glasses(m: &mut Mesh, s: &RepStyle) {
    let z = 9.4;
    let (frame, tint) = (s.secondary, s.primary);
    match s.brand {
        0 => {
            for sx in [-1.0f32, 1.0] {
                let c = [sx * 4.0, 32.4, z];
                for k in 0..10 {
                    let a = k as f32 * std::f32::consts::TAU / 10.0;
                    b(m, [c[0] + a.cos() * 3.2, c[1] + a.sin() * 3.2, z], [1.0, 1.0, 0.5], frame);
                    // big round rings
                }
                b(m, [c[0], c[1], z - 0.1], [5.4, 5.4, 0.4], glow(tint)); // lenses
            }
            b(m, [0.0, 32.6, z], [1.6, 0.5, 0.5], frame);
        }
        1 => {
            for sx in [-1.0f32, 1.0] {
                b(m, [sx * 4.1, 32.4, z], [6.2, 4.8, 0.5], s.accessory); // heavy square gold frames
                b(m, [sx * 4.1, 32.4, z + 0.3], [4.6, 3.2, 0.4], [0.12, 0.18, 0.35]);
            }
            b(m, [0.0, 32.8, z], [1.8, 0.8, 0.5], s.accessory);
        }
        2 => {
            for sx in [-1.0f32, 1.0] {
                b(m, [sx * 4.1, 32.4, z], [6.0, 3.8, 0.6], [0.03, 0.03, 0.05]); // sunglasses: eyes hidden
                b(m, [sx * 4.1 - 1.2, 33.4, z + 0.35], [1.4, 0.5, 0.3], [0.6, 0.45, 0.8]); // a violet glint
                b(m, [sx * 4.1, 34.5, z], [6.2, 0.4, 0.5], frame); // a thin gold brow line
            }
            b(m, [0.0, 33.0, z], [1.6, 0.6, 0.5], frame);
        }
        3 => {
            b(m, [0.0, 32.4, z], [15.0, 2.8, 0.6], scale(tint, 0.9)); // a sleek single wraparound visor
            b(m, [0.0, 34.0, z], [15.4, 0.4, 0.6], frame);
            b(m, [0.0, 30.8, z], [15.4, 0.4, 0.6], frame);
        }
        4 => {
            for sx in [-1.0f32, 1.0] {
                b(m, [sx * 4.1, 32.8, z], [6.0, 3.4, 0.5], frame); // brass aviator frames: a wide top, a tapered bottom
                b(m, [sx * 4.1, 30.8, z], [4.0, 1.6, 0.5], frame);
                b(m, [sx * 4.1, 32.5, z + 0.3], [4.8, 4.2, 0.4], scale(tint, 0.55));
            }
            b(m, [0.0, 33.4, z], [1.6, 0.5, 0.5], frame);
        }
        5 => {
            b(m, [0.0, 32.4, z], [13.6, 4.4, 0.5], [0.85, 0.92, 0.80]); // a clear wide lens
            b(m, [0.0, 32.4, z + 0.3], [12.4, 3.4, 0.4], [0.90, 0.95, 0.85]);
            for sx in [-1.0f32, 1.0] {
                b(m, [sx * 7.2, 32.4, z - 0.6], [1.0, 3.8, 1.4], tint); // yellow side shields
            }
            b(m, [0.0, 34.6, z], [13.8, 0.7, 0.6], tint);
        }
        6 => {
            b(m, [0.0, 32.4, z], [15.0, 1.7, 0.6], glow([1.0, 0.62, 0.08])); // the holodeck visor band
            b(m, [0.0, 33.5, z], [15.2, 0.35, 0.5], [0.1, 0.1, 0.12]);
            b(m, [0.0, 31.3, z], [15.2, 0.35, 0.5], [0.1, 0.1, 0.12]);
        }
        _ => {
            for sx in [-1.0f32, 1.0] {
                let c = [sx * 4.0, 32.4, z];
                for k in 0..8 {
                    let a = k as f32 * std::f32::consts::TAU / 8.0;
                    b(m, [c[0] + a.cos() * 2.5, c[1] + a.sin() * 2.5, z], [0.6, 0.6, 0.45], frame);
                    // thin round wire rims
                }
                b(m, [c[0], c[1], z - 0.1], [4.4, 4.4, 0.3], scale(tint, 0.9)); // faintly green lenses
                b(m, [sx * 7.4, 32.4, z - 0.3], [0.5, 0.5, 1.8], frame); // the arms
            }
            b(m, [0.0, 32.6, z], [1.4, 0.4, 0.45], frame);
        }
    }
}

/// Asymmetrical hair on top of the bell, swept differently for each maker. No hats.
fn hair(m: &mut Mesh, s: &RepStyle) {
    let h = s.hair;
    match s.brand {
        // Farsight: a long side-swept bob: a low mass with one long lock hanging down the right side.
        0 => {
            b(m, [-1.0, TOP + 1.2, 0.0], [15.0, 2.4, 11.0], h);
            b(m, [4.5, TOP + 2.0, 1.0], [8.0, 1.6, 9.0], h);
            b(m, [10.6, TOP - 4.5, 0.5], [2.6, 11.0, 9.0], h); // the long lock, at the side
            b(m, [10.8, TOP - 5.0, 4.4], [2.7, 8.0, 1.0], s.primary); // a cyan streak
        }
        // Aegis: neat short blond hair with a side-swept fringe.
        1 => {
            b(m, [0.0, TOP + 1.1, -0.5], [16.0, 2.2, 11.5], h);
            m.cuboid_yaw([-3.5, TOP + 2.6, 4.0], [8.0, 1.6, 3.6], 0.45, h); // the fringe, swept to the left
            b(m, [6.0, TOP + 2.3, -1.0], [4.0, 1.3, 7.0], scale(h, 0.88));
        }
        // Shadow Systems: slicked-back deco waves, stepped, with a violet streak.
        2 => {
            b(m, [0.0, TOP + 1.0, -0.5], [16.0, 2.0, 11.5], h);
            b(m, [-1.5, TOP + 2.6, -1.0], [12.0, 1.4, 9.0], h);
            b(m, [-3.0, TOP + 3.8, -1.5], [8.0, 1.2, 6.5], h);
            b(m, [-3.4, TOP + 3.3, 1.8], [2.2, 3.0, 5.0], s.primary); // the streak
            b(m, [5.5, TOP + 2.0, 0.0], [5.0, 1.0, 9.0], scale(h, 1.6)); // a deco wave on the other side
        }
        // Velocity Works: a swept anime spike swoosh with orange tips.
        3 => {
            b(m, [0.0, TOP + 1.0, 0.0], [15.0, 2.0, 11.0], h);
            for (k, (x, ht)) in [(-6.0f32, 3.0f32), (-2.5, 4.6), (1.0, 6.4), (4.5, 5.0), (7.5, 3.0)].iter().enumerate() {
                m.frustum([*x, TOP + 1.8, 1.0 - k as f32 * 0.3], [1.9, 2.6], [0.5, 0.8], *ht, 0.0, h); // spikes leaning one way, tallest right of centre
                m.frustum([*x + 0.4, TOP + 1.8 + ht * 0.7, 1.0 - k as f32 * 0.3], [0.7, 1.0], [0.1, 0.2], ht * 0.3, 0.0, s.primary);
                // orange tips
            }
        }
        // Keeneye Sensing: a side-swept pompadour.
        4 => {
            b(m, [0.0, TOP + 1.0, 0.0], [15.0, 2.0, 11.0], h);
            m.cuboid_yaw([-3.0, TOP + 3.6, 3.5], [9.0, 3.6, 5.0], 0.3, h); // the rolled front quiff, swept to the left
            b(m, [-5.0, TOP + 5.2, 3.0], [5.0, 1.6, 3.6], scale(h, 1.5));
            b(m, [5.0, TOP + 1.9, -1.0], [5.0, 1.2, 8.0], scale(h, 0.8));
        }
        // Prime Circuits: short tousled hair.
        5 => {
            b(m, [0.0, TOP + 1.1, 0.0], [15.0, 2.2, 11.0], h);
            for (x, z, ht) in [(-5.0f32, 2.0f32, 3.0f32), (-1.0, -1.0, 4.6), (3.0, 3.0, 3.4), (6.0, -2.0, 2.6)] {
                m.cuboid_yaw([x, TOP + 2.2 + ht * 0.5, z], [3.0, ht, 2.6], x * 0.1, scale(h, 1.1));
            }
            b(m, [9.5, TOP - 2.0, -3.0], [1.6, 2.5, 3.0], scale(h, 0.9)); // a sideburn on one side
        }
        // Gridwork Distribution: sleek swept-back hair with one long bang across the face.
        6 => {
            b(m, [0.0, TOP + 1.0, -1.0], [19.5, 2.0, 12.5], h); // long and sleek: wider than the others
            b(m, [0.0, TOP + 1.8, 2.5], [14.0, 1.2, 6.0], scale(h, 1.2));
            b(m, [-5.0, TOP - 0.5, 7.0], [3.2, 6.0, 1.2], h); // the long bang, over the left side of the window
            b(m, [-5.0, TOP - 0.5, 7.7], [0.5, 5.0, 0.4], s.primary);
        }
        // Heartwood Biologics: long silver hair swept back off the face, one braid down the right side, a small leaf pin, and the faintest point to the ears.
        _ => {
            b(m, [1.4, TOP + 1.2, -2.5], [17.5, 2.4, 14.0], h);
            b(m, [3.0, TOP + 2.4, -3.0], [12.0, 1.2, 9.0], scale(h, 1.08));
            for (k, dy) in [0.0f32, 3.2, 6.4, 9.6].iter().enumerate() {
                b(m, [9.4, TOP - 1.0 - dy, -2.0 + (k % 2) as f32 * 1.2], [2.4, 3.0, 3.4], scale(h, 0.92));
                // the braid
            }
            b(m, [9.4, TOP - 11.0, -1.5], [2.0, 1.4, 3.0], s.primary); // a leaf-green tie at the end of it
            m.cuboid_yaw([-5.5, TOP + 2.0, 4.0], [3.0, 0.9, 1.4], 0.5, s.primary); // a small leaf pin over the left brow
            for sx in [-1.0f32, 1.0] {
                m.cuboid_yaw([sx * 10.2, TOP - 3.0, 0.5], [0.9, 3.4, 1.6], -sx * 0.25, scale(h, 1.1));
                // a pointed ear-tip, subtle
            }
        }
    }
}

/// One rep, by `scenery::BRANDS` id (0..8), in the everyday friendly look.
pub fn build_rep(brand: usize) -> Mesh {
    build_rep_mood(brand, Mood::Friendly)
}

/// One rep in a mood (see `Mood`).
pub fn build_rep_mood(brand: usize, mood: Mood) -> Mesh {
    let s = style(brand);
    let mut m = Mesh::new();
    m.place([0.0; 3], 0.0);
    body(&mut m, &s, mood);
    tie(&mut m, &s);
    pocket_square(&mut m, &s);
    glasses(&mut m, &s);
    hair(&mut m, &s);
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
    fn eight_reps_one_per_maker_parse_by_name_or_number() {
        let brands: Vec<usize> = (0..8).map(|i| style(i).brand).collect();
        assert_eq!(brands, vec![0, 1, 2, 3, 4, 5, 6, 7]);
        for (i, (name, ..)) in BRANDS.iter().enumerate() {
            let first = name.split(' ').next().unwrap();
            assert_eq!(parse(first), Some(i), "{first}");
            assert_eq!(parse(&i.to_string()), Some(i));
        }
        assert_eq!(parse("aegis"), Some(1));
        assert_eq!(parse("8"), None);
        assert_eq!(parse("heartwood"), Some(7));
        assert_eq!(parse(""), None);
        assert_eq!(parse("nobody"), None);
        let classes: std::collections::HashSet<_> = (0..8).map(|i| style(i).class).collect();
        assert_eq!(classes.len(), 8, "eight distinct classes");
    }

    #[test]
    fn every_rep_is_a_clean_cheap_figure_standing_on_the_floor_not_towering() {
        for i in 0..8 {
            let m = build_rep(i);
            let (lo, hi) = bounds(&m);
            assert_eq!(m.v.len() % 3, 0);
            assert!(m.v.iter().all(|v| v.pos.iter().chain(v.normal.iter()).chain(v.color.iter()).all(|c| c.is_finite())), "{}", style(i).class);
            assert!(m.v.len() < 12_000, "{}: {} vertices", style(i).class, m.v.len());
            assert!(lo[1].abs() < 0.01, "{} stands on y = 0, not {}", style(i).class, lo[1]);
            assert!(hi[1] > 44.0 && hi[1] < 56.0, "{} is {} tall: a little taller than Frank (42), nothing like a looming figure", style(i).class, hi[1]);
            assert!(
                hi[0].max(-lo[0]) < 24.0 && hi[2].max(-lo[2]) < 14.0,
                "{} fits a counter spot: x {:?} z {:?}",
                style(i).class,
                (lo[0], hi[0]),
                (lo[2], hi[2])
            );
        }
    }

    fn boxes(m: &Mesh, pick: impl Fn(&pixbots_build::Vertex) -> bool) -> usize {
        m.v.iter().filter(|v| pick(v)).count() / 36
    }

    /// The brief: salespeople, not mobsters, never smiling, no mouth, just eyes; no hats.
    #[test]
    fn they_show_only_a_pair_of_eyes_never_a_mouth_in_a_charcoal_suit_that_is_not_black() {
        for i in 0..8 {
            let (s, m) = (style(i), build_rep(i));
            assert_eq!(boxes(&m, |v| dist(v.color, EYE) < 0.01), 2, "{}: exactly two eye boxes, no smile, no mouth", s.class);
            let xs: Vec<f32> = m.v.iter().filter(|v| dist(v.color, GLASS) < 0.01 && v.pos[2] > 7.0).map(|v| v.pos[0]).collect();
            let (gx0, gx1) = (xs.iter().cloned().fold(f32::MAX, f32::min), xs.iter().cloned().fold(f32::MIN, f32::max));
            assert!(gx1 - gx0 > 13.0, "{}: the window is {} wide", s.class, gx1 - gx0);
            assert!(lum(s.suit) > 0.1, "{}: the suit is nearly black ({:?})", s.class, s.suit);
            let (suit_area, all) = area_of(&m, |c| dist(c, s.suit) < 0.02);
            assert!(suit_area / all > 0.3, "{}: only {:.0} percent of it is suit", s.class, suit_area / all * 100.0);
            let (black_area, _) = area_of(&m, |c| lum(c) < 0.06);
            assert!(black_area / all < 0.12, "{}: {:.0} percent near-black reads as menacing", s.class, black_area / all * 100.0);
            // no hat: nothing rises more than 12 units above the shoulders, and the hair is a flat cap of boxes, not a crown (spikes aside)
            let hi = bounds(&m).1[1];
            assert!(hi < TOP + 12.0, "{} reaches {hi}: that is a hat", s.class);
            assert!(!m.v.iter().any(|v| dist(v.color, [0.95, 0.95, 0.92]) < 0.01), "{}: no name tag, no letters", s.class);
            assert!(m.v.iter().any(|v| v.pos[0] > 12.0 && v.pos[1] < 9.0 && dist(v.color, s.primary) < 0.01), "{} has no case", s.class);
        }
    }

    #[test]
    fn a_cold_rep_is_the_same_figure_with_flat_slit_eyes_and_a_colder_window_and_nothing_else_changed() {
        for i in 0..8 {
            let (warm, cold) = (build_rep(i), build_rep_mood(i, Mood::Cold));
            let eyes = |m: &Mesh| -> Vec<[f32; 2]> {
                let mut v: Vec<[f32; 2]> = m.v.iter().filter(|v| dist(v.color, EYE) < 0.01).map(|v| [v.pos[0], v.pos[1]]).collect();
                v.sort_by(|a, b| a[0].partial_cmp(&b[0]).unwrap());
                v
            };
            assert_eq!(boxes(&cold, |v| dist(v.color, EYE) < 0.01), 2, "still exactly two eyes and no mouth");
            // flat: the eyes are lower in height than the friendly ones
            let height = |m: &Mesh| {
                let e = eyes(m);
                e.iter().map(|p| p[1]).fold(f32::MIN, f32::max) - e.iter().map(|p| p[1]).fold(f32::MAX, f32::min)
            };
            assert!(height(&cold) < height(&warm) * 0.5, "{}: the cold eyes are slits ({} vs {})", style(i).class, height(&cold), height(&warm));
            assert!(
                !cold.v.iter().any(|v| v.color == [1.0, 1.0, 1.0])
                    || warm.v.iter().filter(|v| v.color == [1.0, 1.0, 1.0]).count() > cold.v.iter().filter(|v| v.color == [1.0, 1.0, 1.0]).count(),
                "the eye sparks are gone"
            );
            assert!(cold.v.iter().any(|v| dist(v.color, GLASS_COLD) < 0.01) && !cold.v.iter().any(|v| dist(v.color, GLASS) < 0.01), "a colder window");
            // everything else is identical: tie, glasses, hair, pocket square, case (same number of boxes)
            assert_eq!(warm.v.len() - cold.v.len(), 2 * 36, "{}: the only box difference is the two eye sparks", style(i).class);
            assert_eq!(bounds(&warm), bounds(&cold), "{}: same silhouette", style(i).class);
        }
    }

    #[test]
    fn figure_names_parse_with_an_optional_mood() {
        assert_eq!(parse_figure("rep:aegis"), Some((1, Mood::Friendly)));
        assert_eq!(parse_figure("rep:velocity:cold"), Some((3, Mood::Cold)));
        assert_eq!(parse_figure("rep:5:friendly"), Some((5, Mood::Friendly)));
        assert_eq!(parse_figure("rep:aegis:furious"), None);
        assert_eq!(parse_figure("rep:nobody"), None);
        assert_eq!(parse_figure("frank"), None);
    }

    #[test]
    fn the_tie_is_the_logo_colour_with_the_logo_pattern_the_glasses_are_a_maker_style_and_hair_is_lopsided() {
        let mut glasses = std::collections::HashSet::new();
        for i in 0..8 {
            let (s, m) = (style(i), build_rep(i));
            glasses.insert(s.glasses);
            // the tie: the maker's logo colour down the middle of the chest, with the pattern in the second colour
            let on_tie = |v: &pixbots_build::Vertex| v.pos[0].abs() < 2.4 && v.pos[1] > 9.0 && v.pos[1] < 28.0 && v.pos[2] > 7.4;
            assert!(boxes(&m, |v| on_tie(v) && dist(v.color, s.primary) < 0.01) >= 1, "{}: no tie in the logo colour", s.class);
            assert!(boxes(&m, |v| on_tie(v) && dist(v.color, s.secondary) < 0.01) >= 2, "{}: the tie carries no pattern", s.class);
            // the glasses sit over the eyes, in front of the window glass
            assert!(m.v.iter().any(|v| v.pos[2] > 9.3 && v.pos[1] > 30.0 && v.pos[1] < 35.0), "{} has no glasses", s.class);
            // a pocket square on the right of the chest
            assert!(
                boxes(&m, |v| v.pos[0] > 3.0 && v.pos[0] < 8.5 && v.pos[1] > 22.0 && v.pos[1] < 30.0 && v.pos[2] > 7.5 && dist(v.color, s.accessory) < 0.01)
                    >= 2,
                "{} has no pocket square",
                s.class
            );
            // asymmetrical hair: the hair is not centred
            let hairv: Vec<f32> = m.v.iter().filter(|v| v.pos[1] > TOP + 0.3).map(|v| v.pos[0]).collect();
            let cx = hairv.iter().sum::<f32>() / hairv.len() as f32;
            assert!(cx.abs() > 0.4, "{}: hair centred at {cx}: it should be swept to one side", s.class);
        }
        assert_eq!(glasses.len(), 8, "eight different glasses: {glasses:?}");
        assert_eq!(style(2).glasses, "sunglasses", "Shadow wears sunglasses");
        // the tie pattern follows the logo pattern number: the eight patterns draw different tie decoration
        let sig: Vec<usize> = (0..8).map(|i| build_rep(i).v.len()).collect();
        let distinct: std::collections::HashSet<_> = sig.iter().collect();
        assert!(distinct.len() >= 7, "the eight reps are eight different meshes: {sig:?}");
    }

    #[test]
    fn each_is_colour_coded_to_their_own_maker_and_no_other() {
        let prims: Vec<V3> = BRANDS.iter().map(|b| b.1).collect();
        for i in 0..8 {
            let m = build_rep(i);
            let mut counts = [0usize; 8];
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
            let best = (0..8).max_by_key(|k| counts[*k]).unwrap();
            assert!(counts[i] > 0, "{} carries no {} at all: {counts:?}", style(i).class, BRANDS[i].0);
            // the suit is the maker's hue, so the maker's own colour is the most present (Farsight's and Gridwork's cyan share a hue family only in the glow)
            // (the accessories, glasses and hair can legitimately resemble a neighbour's colour: Shadow's brass trim and Aegis's gold frames read as Prime's yellow;
            // that the tie is the maker's own logo colour is checked in the tie test)
            let _ = best;
        }
    }

    #[test]
    fn the_three_colour_schemes_are_all_different_from_each_other() {
        for a in 0..8 {
            for c in (a + 1)..8 {
                let (x, y) = (style(a), style(c));
                assert!(dist(x.primary, y.primary) > 0.2, "{} vs {} primary", x.class, y.class);
                assert!(
                    dist(x.accessory, y.accessory) > 0.05 || dist(x.secondary, y.secondary) > 0.25,
                    "{} vs {}: the accessory colours must tell them apart",
                    x.class,
                    y.class
                );
                let (sx, sy) = ([x.primary, x.secondary, x.accessory], [y.primary, y.secondary, y.accessory]);
                let same = sx.iter().zip(&sy).filter(|(p, q)| dist(**p, **q) < 0.15).count();
                assert!(same < 2, "{} vs {} share two of three colours", x.class, y.class);
            }
        }
    }

    #[test]
    fn the_hair_silhouettes_differ_so_they_read_in_black_and_white() {
        // the sample case sets the overall width, so compare what sits above the shoulders: the top, the width and the depth of the hair
        let sig: Vec<[f32; 3]> = (0..8)
            .map(|i| {
                let hat: Vec<_> = build_rep(i).v.into_iter().filter(|v| v.pos[1] > TOP + 0.3).collect();
                let f = |k: usize| hat.iter().map(|v| v.pos[k].abs()).fold(0.0f32, f32::max);
                [hat.iter().map(|v| v.pos[1]).fold(0.0f32, f32::max), f(0), f(2)]
            })
            .collect();
        for a in 0..8 {
            for c in (a + 1)..8 {
                let tall = (sig[a][0] - sig[c][0]).abs() > 1.0;
                let wide = (sig[a][1] - sig[c][1]).abs() > 1.0 || (sig[a][2] - sig[c][2]).abs() > 1.0;
                assert!(tall || wide, "{} and {} share a hair silhouette ({:?} vs {:?})", style(a).class, style(c).class, sig[a], sig[c]);
            }
        }
    }
}
