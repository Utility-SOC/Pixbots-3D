//! What a shot looks like. Every synergy has a little model built from boxes, and a packet's shot is **all of its synergies at once, each as big as its
//! share of the packet** (a 70 percent fire, 30 percent kinetic shot is a big flame with a small bullet trailing it). The models, with the front of the
//! shot toward local -Z:
//!
//! | synergy | model |
//! |---|---|
//! | raw | red bolts of energy: pew pew |
//! | fire | a flame: a bright head and a ragged tail that flickers |
//! | ice | an icicle: a long pointed prism, pale and glassy |
//! | lightning | a lightning bolt, straight at the head and breaking into a jagged chain behind |
//! | vortex | a tiny black hole: a black core in a glowing, spinning accretion ring |
//! | poison | a green blob trailing green particles |
//! | explosion | an AIM-120 style missile: white body, dark nose, tail fins, mid wings, an exhaust flame |
//! | kinetic | a bullet: brass case, copper nose, a tracer streak |
//! | pierce | a spear: a long shaft, a leaf-shaped steel head, fletching |
//! | vampiric | a drop of blood with two little fangs |
//! | nuclear | a bomb like Fat Man: a chubby egg, a black band, a square box-fin tail |
//!
//! A part is a box (centre, size, a roll about the shot's axis, a yaw) with a colour; glowing parts are drawn unlit. Enemy shots use the same models matte
//! and darker ("shiny is mine, matte is danger").

use pixbots_sim::SYNERGIES;

type V3 = [f32; 3];

/// One box of a shot model, in the shot's own frame (front toward -Z, the shot's position at the origin).
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Part {
    pub c: V3,
    pub size: V3,
    /// Rotation about the shot's own axis (a diamond head, a leaning fin), radians.
    pub roll: f32,
    /// Rotation about the vertical (zigzags), radians.
    pub yaw: f32,
    pub col: V3,
    pub glow: bool,
}

fn p(c: V3, size: V3, col: V3, glow: bool) -> Part {
    Part { c, size, roll: 0.0, yaw: 0.0, col, glow }
}

fn rolled(mut part: Part, roll: f32) -> Part {
    part.roll = roll;
    part
}

/// Half the length of an element's model at scale 1: how far it reaches either side of its centre.
pub fn half_length(elem: u8) -> f32 {
    match elem {
        0 => 4.0,
        1 => 5.0,
        2 => 5.5,
        3 => 6.0,
        4 => 3.2,
        5 => 6.0,
        6 => 6.5,
        7 => 4.0,
        8 => 6.5,
        9 => 4.0,
        _ => 5.5, // the bomb
    }
}

/// The nuclear bomb's slot after the ten synergies.
pub const BOMB: u8 = 10;

/// The parts of one element's model at scale 1, centred on the origin. `t` is seconds (flicker, spin) and `seed` varies it between shots.
pub fn element_parts(elem: u8, t: f32, seed: f32) -> Vec<Part> {
    let fl = |k: f32| ((t * 31.0 + seed * 7.0 + k * 2.1).sin() * 0.5 + 0.5) as f32; // 0..1 flicker
    match elem {
        // raw: red bolts of energy
        0 => vec![
            p([0.0, 0.0, 0.0], [0.9, 0.9, 8.0], [1.0, 0.15, 0.10], true),
            p([0.0, 0.0, 0.0], [0.4, 0.4, 6.4], [1.0, 0.80, 0.70], true),
            p([0.0, 0.0, 4.6], [0.7, 0.7, 2.6], [1.0, 0.20, 0.12], true),
            p([0.0, 0.0, -4.2], [0.5, 0.5, 1.2], [1.0, 0.95, 0.9], true),
        ],
        // fire: a flame, bright head, ragged tail
        1 => vec![
            p([0.0, 0.0, -2.8], [2.2, 2.2, 3.0], [1.0, 0.85, 0.25], true),
            p([0.0, 0.0, -0.4], [2.8, 2.8, 3.6], [1.0, 0.48, 0.08], true),
            p([0.0, 0.3 * fl(1.0), 2.8], [2.1, 2.1 + fl(2.0), 3.4], [1.0, 0.32, 0.06], true),
            p([0.3 * fl(3.0), 0.7 + 0.5 * fl(4.0), 5.6], [1.3, 1.3, 3.0], [0.85, 0.16, 0.05], true),
            p([-0.4 * fl(5.0), 1.1 + 0.6 * fl(6.0), 8.2], [0.7, 0.7, 2.0], [0.6, 0.10, 0.04], true),
        ],
        // ice: an icicle
        2 => vec![
            p([0.0, 0.0, 3.6], [2.2, 2.2, 3.0], [0.70, 0.88, 1.0], false),
            p([0.0, 0.0, 1.0], [1.7, 1.7, 3.0], [0.76, 0.92, 1.0], false),
            p([0.0, 0.0, -1.7], [1.2, 1.2, 3.0], [0.82, 0.95, 1.0], false),
            p([0.0, 0.0, -4.1], [0.7, 0.7, 2.2], [0.90, 0.98, 1.0], false),
            p([0.0, 0.0, -5.5], [0.25, 0.25, 1.3], [1.0, 1.0, 1.0], true),
            p([0.0, 0.5, 1.0], [0.4, 0.4, 7.0], [1.0, 1.0, 1.0], true), // a glint along the top
        ],
        // lightning: a bolt that breaks up into a jagged chain behind it
        3 => {
            let mut v = vec![p([0.0, 0.0, -4.0], [0.8, 0.8, 3.0], [1.0, 1.0, 0.75], true), p([0.0, 0.0, -4.0], [1.5, 1.5, 3.0], [0.5, 0.6, 1.0], true)];
            let (mut x, mut z) = (0.0f32, -2.2f32);
            for k in 0..6 {
                let amp = 0.35 + 0.18 * k as f32; // the further back, the more jagged
                let dir = if k % 2 == 0 { 1.0 } else { -1.0 };
                let yaw = dir * amp * (0.8 + 0.4 * fl(k as f32));
                let len = 2.4;
                let seg =
                    Part { c: [x + yaw.sin() * len * 0.5, 0.0, z + len * 0.5], size: [0.55, 0.55, len], roll: 0.0, yaw, col: [1.0, 1.0, 0.65], glow: true };
                x += yaw.sin() * len;
                z += yaw.cos() * len;
                v.push(seg);
                if k >= 2 {
                    v.push(Part { c: [x, 0.0, z], size: [0.9, 0.9, 0.9], roll: 0.785, yaw: 0.0, col: [0.55, 0.7, 1.0], glow: true });
                    // a chain link at each break
                }
            }
            v
        }
        // vortex: a tiny black hole in a spinning ring
        4 => {
            let mut v = vec![p([0.0, 0.0, 0.0], [2.0, 2.0, 2.0], [0.0, 0.0, 0.02], true)];
            for k in 0..10 {
                let a = t * 9.0 + k as f32 * std::f32::consts::TAU / 10.0;
                v.push(p([a.cos() * 3.0, a.sin() * 3.0, 0.0], [0.8, 0.8, 0.5], [0.75, 0.45, 1.0], true));
                if k % 2 == 0 {
                    let b = -t * 13.0 + k as f32;
                    v.push(p([b.cos() * 1.9, b.sin() * 1.9, 0.0], [0.5, 0.5, 0.4], [1.0, 0.85, 0.6], true));
                    // the white-hot inner rim
                }
            }
            for k in 0..3 {
                let a = t * 6.0 + k as f32 * 2.1;
                v.push(p([a.cos() * (3.6 - k as f32 * 0.4), a.sin() * (3.6 - k as f32 * 0.4), 1.8 + k as f32 * 1.4], [0.5, 0.5, 0.5], [0.5, 0.3, 0.9], true));
                // spiralling motes
            }
            v
        }
        // poison: a green blob trailing green particles
        5 => {
            let sq = 1.0 + 0.1 * (t * 14.0 + seed).sin();
            let mut v = vec![
                p([0.0, 0.0, -2.0], [2.6 * sq, 2.2 / sq, 3.0], [0.30, 0.85, 0.20], true),
                p([0.0, 0.0, -2.2], [1.6, 1.4, 2.0], [0.60, 1.0, 0.40], true),
                p([0.5, 0.7, -3.3], [0.7, 0.7, 0.5], [0.9, 1.0, 0.7], true),
            ];
            for k in 0..5 {
                let z = 0.8 + k as f32 * 1.7;
                let wob = (t * 9.0 + seed + k as f32 * 1.7).sin();
                v.push(p([wob * 0.7, 0.6 * (t * 7.0 + k as f32 + seed).cos(), z], [0.9 - k as f32 * 0.14; 3], [0.25, 0.75 - k as f32 * 0.05, 0.15], true));
            }
            v
        }
        // explosion: an AIM-120 missile
        6 => {
            let white = [0.90, 0.92, 0.94];
            let mut v = vec![
                p([0.0, 0.0, 0.5], [1.1, 1.1, 8.0], white, false),
                p([0.0, 0.0, -4.4], [0.95, 0.95, 1.8], [0.22, 0.22, 0.25], false),
                p([0.0, 0.0, -5.7], [0.55, 0.55, 1.1], [0.12, 0.12, 0.14], false),
                p([0.0, 0.0, 1.0], [1.2, 1.2, 0.5], [0.35, 0.45, 0.30], false), // the green band
            ];
            for sgn in [-1.0f32, 1.0] {
                v.push(p([sgn * 1.5, 0.0, 3.5], [2.2, 0.15, 2.0], white, false)); // tail fins
                v.push(p([0.0, sgn * 1.5, 3.5], [0.15, 2.2, 2.0], white, false));
                v.push(p([sgn * 1.2, 0.0, -1.2], [1.6, 0.12, 1.4], [0.80, 0.82, 0.85], false)); // mid wings
                v.push(p([0.0, sgn * 1.2, -1.2], [0.12, 1.6, 1.4], [0.80, 0.82, 0.85], false));
            }
            v.push(p([0.0, 0.0, 5.8 + fl(1.0)], [0.9, 0.9, 2.6 + 1.2 * fl(2.0)], [1.0, 0.55, 0.12], true)); // the exhaust
            v.push(p([0.0, 0.0, 5.1], [0.5, 0.5, 1.4], [1.0, 0.95, 0.8], true));
            v
        }
        // kinetic: a bullet
        7 => vec![
            p([0.0, 0.0, 0.0], [1.0, 1.0, 3.2], [0.90, 0.72, 0.25], false),
            p([0.0, 0.0, -2.3], [0.78, 0.78, 1.5], [0.78, 0.42, 0.20], false),
            p([0.0, 0.0, -3.2], [0.4, 0.4, 0.6], [0.65, 0.35, 0.18], false),
            p([0.0, 0.0, 1.6], [1.12, 1.12, 0.4], [0.60, 0.45, 0.12], false),
            p([0.0, 0.0, 5.0], [0.35, 0.35, 5.0], [1.0, 0.82, 0.45], true), // a tracer streak
        ],
        // pierce: a spear
        8 => {
            let steel = [0.86, 0.89, 0.95];
            vec![
                p([0.0, 0.0, 2.0], [0.35, 0.35, 11.0], [0.55, 0.40, 0.25], false),
                p([0.0, 0.0, -4.4], [1.9, 0.22, 3.4], steel, false), // the leaf-shaped head: two crossed plates and a point
                p([0.0, 0.0, -4.4], [0.22, 1.9, 3.4], steel, false),
                p([0.0, 0.0, -6.4], [0.5, 0.5, 1.5], [1.0, 1.0, 1.0], true),
                p([0.0, 0.0, 6.6], [1.3, 0.12, 1.8], [0.85, 0.2, 0.2], false), // fletching
                p([0.0, 0.0, 6.6], [0.12, 1.3, 1.8], [0.9, 0.9, 0.9], false),
            ]
        }
        // vampiric: a blood drop with little fangs
        9 => vec![
            p([0.0, 0.0, -0.5], [2.6, 2.6, 2.6], [0.72, 0.04, 0.08], false),
            p([0.0, 0.0, 1.9], [1.9, 1.9, 2.2], [0.66, 0.03, 0.07], false),
            p([0.0, 0.0, 3.9], [1.1, 1.1, 2.0], [0.60, 0.03, 0.06], false),
            p([0.0, 0.0, 5.4], [0.5, 0.5, 1.4], [0.55, 0.02, 0.05], false),
            p([0.5, 0.7, -1.5], [0.7, 0.7, 0.5], [1.0, 0.55, 0.6], true), // the shine
            rolled(p([-0.7, -0.5, -2.0], [0.35, 1.0, 0.35], [1.0, 1.0, 0.95], false), 0.2), // two tiny fangs at the front
            rolled(p([0.7, -0.5, -2.0], [0.35, 1.0, 0.35], [1.0, 1.0, 0.95], false), -0.2),
        ],
        // the nuclear bomb: a chubby egg, a black band, square fins
        _ => {
            let (olive, dark) = ([0.72, 0.68, 0.24], [0.16, 0.16, 0.12]);
            vec![
                p([0.0, 0.0, 0.0], [4.6, 4.6, 5.2], olive, false),
                p([0.0, 0.0, -3.2], [3.6, 3.6, 2.2], olive, false),
                p([0.0, 0.0, -4.6], [2.0, 2.0, 1.0], [0.60, 0.56, 0.20], false),
                p([0.0, 0.0, 3.4], [3.4, 3.4, 2.2], olive, false),
                p([0.0, 0.0, -0.6], [4.9, 4.9, 0.7], dark, false), // the black band
                p([0.0, 2.9, 6.4], [5.6, 0.4, 2.6], dark, false),  // the square box-fin tail: four walls
                p([0.0, -2.9, 6.4], [5.6, 0.4, 2.6], dark, false),
                p([2.9, 0.0, 6.4], [0.4, 5.6, 2.6], dark, false),
                p([-2.9, 0.0, 6.4], [0.4, 5.6, 2.6], dark, false),
                p([0.0, 0.0, 5.2], [2.0, 2.0, 1.6], dark, false), // the strut from the body to the cage
            ]
        }
    }
}

/// The parts of a whole shot: every synergy in its share, the biggest at the front and the rest trailing behind it, each scaled by the square root of its share
/// (so its area follows the share); the nuclear synergy is the bomb, and an old-rule warhead (fire or explosion hit hard enough) draws the bomb for those two. `classic` is the weapon kind of a shot that has
/// no packet (1 vortex, 2 explosive, 3 nuclear), `dmg` sizes the whole shot, `enemy` draws it matte and darker.
pub fn compose(mix: &[u8; SYNERGIES], classic: u8, nuclear: bool, dmg: f32, t: f32, seed: f32, enemy: bool) -> Vec<Part> {
    let total: f32 = mix.iter().map(|m| *m as f32).sum();
    let mut shares: Vec<(u8, f32)> = Vec::new();
    if total <= 0.0 {
        shares.push((
            match classic {
                1 => 4,
                2 => 6,
                3 => BOMB,
                _ => 7,
            },
            1.0,
        ));
    } else {
        let mut s: Vec<f32> = mix.iter().map(|m| *m as f32 / total).collect();
        if nuclear && s[BOMB as usize] <= 0.0 {
            // a warhead from the old rule (a very hard fire or explosion shot): the bomb stands for those two
            let n = s[1] + s[6];
            s[1] = 0.0;
            s[6] = 0.0;
            if n > 0.0 {
                shares.push((BOMB, n));
            }
        }
        for (k, v) in s.iter().enumerate() {
            if *v >= 0.08 {
                shares.push((k as u8, *v));
            }
        }
        if shares.is_empty() {
            let best = mix.iter().enumerate().max_by_key(|(_, m)| **m).map_or(7, |(k, _)| k as u8);
            shares.push((best, 1.0));
        }
    }
    shares.sort_by(|a, b| b.1.partial_cmp(&a.1).unwrap_or(std::cmp::Ordering::Equal));
    let girth = if dmg > 0.0 { (dmg / 60.0).powf(0.25).clamp(0.8, 1.1) } else { 1.0 };
    let mut out = Vec::new();
    let mut z = 0.0f32; // where the next model's centre sits (local +Z is behind the shot)
    let mut prev_half = 0.0f32;
    for (i, (elem, share)) in shares.iter().enumerate() {
        let s = share.sqrt().clamp(0.35, 1.0) * girth;
        let half = half_length(*elem) * s;
        if i > 0 {
            z += prev_half + half + 0.3 * girth;
        }
        prev_half = half;
        for mut part in element_parts(*elem, t, seed) {
            part.c = [part.c[0] * s, part.c[1] * s, part.c[2] * s + z];
            part.size = [part.size[0] * s, part.size[1] * s, part.size[2] * s];
            if enemy {
                part.glow = false;
                part.col = [part.col[0] * 0.62, part.col[1] * 0.55, part.col[2] * 0.55];
            }
            out.push(part);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extent(parts: &[Part]) -> (f32, f32) {
        let lo = parts.iter().map(|p| p.c[2] - p.size[2] * 0.5).fold(f32::MAX, f32::min);
        let hi = parts.iter().map(|p| p.c[2] + p.size[2] * 0.5).fold(f32::MIN, f32::max);
        (lo, hi)
    }

    #[test]
    fn every_synergy_and_the_bomb_has_a_finite_model_of_boxes_that_stays_near_its_half_length() {
        for e in 0..=BOMB {
            for t in [0.0f32, 0.37, 2.9] {
                let parts = element_parts(e, t, 1.3);
                assert!(parts.len() >= 4, "elem {e}: {} parts", parts.len());
                for q in &parts {
                    assert!(q.c.iter().chain(q.size.iter()).chain(q.col.iter()).all(|x| x.is_finite()), "elem {e}");
                    assert!(q.size.iter().all(|s| *s > 0.0), "elem {e}: a box with no size");
                }
                let (lo, hi) = extent(&parts);
                assert!(hi - lo < half_length(e) * 2.0 + 6.0, "elem {e}: {} long, half length {}", hi - lo, half_length(e));
                assert!(parts.iter().all(|q| q.c[0].abs() < 8.0 && q.c[1].abs() < 8.0), "elem {e} stays near its axis");
            }
        }
    }

    #[test]
    fn the_models_are_what_the_brief_says() {
        let has = |e: u8, f: &dyn Fn(&Part) -> bool| element_parts(e, 0.0, 0.0).iter().any(|q| f(q));
        let red = |c: V3| c[0] > 0.8 && c[1] < 0.3 && c[2] < 0.3;
        assert!(has(0, &|q| red(q.col) && q.glow), "raw is red energy");
        assert!(has(1, &|q| q.glow && q.col[0] > 0.9 && q.col[1] > 0.4 && q.col[2] < 0.3), "fire is flame coloured and glows");
        assert!(element_parts(2, 0.0, 0.0).iter().filter(|q| !q.glow).all(|q| q.col[2] > 0.95 && q.col[0] < 0.95), "ice is pale blue");
        let mut widths: Vec<f32> = element_parts(2, 0.0, 0.0).iter().filter(|q| !q.glow).map(|q| q.size[0]).collect();
        widths.sort_by(|a, b| a.partial_cmp(b).unwrap());
        assert!(widths.len() >= 4 && widths[0] < 1.0 && widths[widths.len() - 1] > 2.0, "an icicle tapers to a point: {widths:?}");
        assert!(element_parts(3, 0.0, 0.0).iter().filter(|q| q.yaw != 0.0).count() >= 6, "lightning zigzags");
        let jag: Vec<f32> = element_parts(3, 0.0, 0.0).iter().filter(|q| q.yaw != 0.0).map(|q| q.yaw.abs()).collect();
        assert!(jag.last().unwrap() > jag.first().unwrap(), "and gets more jagged toward the back");
        assert!(has(4, &|q| q.col[0] < 0.05 && q.col[1] < 0.05 && q.size[0] >= 2.0), "a black hole core");
        assert!(element_parts(4, 0.0, 0.0).len() > 10, "with a ring round it");
        assert!(element_parts(5, 0.0, 0.0).iter().filter(|q| q.col[1] > q.col[0] + 0.25).count() >= 6, "poison is green, a blob and a trail");
        let m = element_parts(6, 0.0, 0.0);
        assert!(m.iter().filter(|q| q.size[1] < 0.2 || q.size[0] < 0.2).count() >= 8, "a missile has fins and wings");
        assert!(m.iter().any(|q| q.glow && q.col[0] > 0.9), "and an exhaust flame");
        assert!(element_parts(7, 0.0, 0.0).iter().any(|q| q.col[0] > 0.85 && q.col[1] > 0.65 && !q.glow), "a brass bullet");
        let spear = element_parts(8, 0.0, 0.0);
        let (lo, hi) = extent(&spear);
        assert!(hi - lo > 11.0, "a spear is long: {}", hi - lo);
        assert!(
            element_parts(9, 0.0, 0.0).iter().filter(|q| q.col[0] > 0.95 && q.col[1] > 0.95 && q.size[1] > q.size[0]).count() == 2,
            "a drop with two fangs"
        );
        let bomb = element_parts(BOMB, 0.0, 0.0);
        assert!(
            bomb.iter().filter(|q| q.size[0] > 5.0 && q.size[1] < 0.5).count() == 2 && bomb.iter().filter(|q| q.size[1] > 5.0 && q.size[0] < 0.5).count() == 2,
            "a box-fin tail"
        );
        assert!(bomb.iter().map(|q| q.size[0]).fold(0.0f32, f32::max) >= 5.0 && bomb[0].size[0] > 4.0, "chubby");
    }

    #[test]
    fn a_shot_is_built_from_every_synergy_in_proportion_to_its_share() {
        let mut mix = [0u8; SYNERGIES];
        mix[1] = 180; // fire 70 percent
        mix[7] = 75; // kinetic 30 percent
        let parts = compose(&mix, 0, false, 100.0, 0.0, 0.0, false);
        let flame = element_parts(1, 0.0, 0.0);
        let bullet = element_parts(7, 0.0, 0.0);
        assert_eq!(parts.len(), flame.len() + bullet.len(), "both models are there");
        // the bigger share is the bigger model and sits at the front
        let max_w = |pick: &dyn Fn(&Part) -> bool| parts.iter().filter(|q| pick(q)).map(|q| q.size[0]).fold(0.0f32, f32::max);
        let fire_w = max_w(&|q| q.col[0] > 0.9 && q.col[2] < 0.3 && q.glow);
        let kin_w = max_w(&|q| !q.glow && q.col[0] > 0.85 && q.col[1] > 0.65);
        assert!(fire_w > kin_w * 1.5, "70 percent fire is much bigger than 30 percent kinetic: {fire_w} vs {kin_w}");
        let front = parts.iter().map(|q| q.c[2]).fold(f32::MAX, f32::min);
        assert!(parts.iter().filter(|q| q.glow && q.col[0] > 0.9 && q.col[2] < 0.3).any(|q| q.c[2] <= front + 3.0), "the biggest share leads");
        // an even split makes two models of the same scale
        let mut even = [0u8; SYNERGIES];
        even[2] = 128;
        even[9] = 127;
        let both = compose(&even, 0, false, 100.0, 0.0, 0.0, false);
        let ice_w = both.iter().filter(|q| q.col[2] > 0.95 && q.col[0] < 0.95).map(|q| q.size[0]).fold(0.0f32, f32::max);
        let drop_w = both.iter().filter(|q| q.col[0] > 0.6 && q.col[1] < 0.1).map(|q| q.size[0]).fold(0.0f32, f32::max);
        assert!(ice_w > 1.4 && drop_w > 1.4, "{ice_w} {drop_w}");
        // a trace (under 8 percent) is not drawn
        let mut trace = [0u8; SYNERGIES];
        trace[7] = 240;
        trace[3] = 10;
        assert_eq!(compose(&trace, 0, false, 100.0, 0.0, 0.0, false).len(), bullet.len());
    }

    #[test]
    fn a_nuclear_shot_is_a_bomb_scaled_by_its_nuclear_share_with_the_rest_trailing_and_classic_kinds_have_their_own_models() {
        let mut mix = [0u8; SYNERGIES];
        mix[10] = 200;
        mix[6] = 0;
        mix[7] = 55;
        let parts = compose(&mix, 3, true, 400.0, 0.0, 0.0, false);
        let bomb = element_parts(BOMB, 0.0, 0.0);
        assert!(parts.len() > bomb.len(), "a bomb and a bullet behind it");
        assert!(parts.iter().any(|q| q.col == [0.16 * 1.0 * 1.0, 0.16, 0.12] || (q.col[0] - 0.16).abs() < 1e-3), "the bomb's dark fins");
        assert!(!parts.iter().any(|q| q.glow && q.col[0] > 0.9 && q.col[2] < 0.3), "nothing but the bomb and the bullet");
        // an old-rule warhead (a very hard fire shot) folds fire and explosion into the bomb
        let mut hot = [0u8; SYNERGIES];
        hot[1] = 150;
        hot[6] = 105;
        assert_eq!(compose(&hot, 3, true, 900.0, 0.0, 0.0, false).len(), bomb.len());
        // classic shots, no packet
        let zero = [0u8; SYNERGIES];
        assert!(compose(&zero, 1, false, 0.0, 0.0, 0.0, false).iter().any(|q| q.col[0] < 0.05 && q.size[0] >= 2.0), "the classic vortex is a black hole");
        assert_eq!(compose(&zero, 2, false, 0.0, 0.0, 0.0, false).len(), element_parts(6, 0.0, 0.0).len(), "the classic explosive is the missile");
        assert_eq!(compose(&zero, 3, true, 0.0, 0.0, 0.0, false).len(), bomb.len(), "the classic nuke is the bomb");
        // enemy shots are matte and darker
        let mine = compose(&zero, 2, false, 0.0, 0.0, 0.0, false);
        let theirs = compose(&zero, 2, false, 0.0, 0.0, 0.0, true);
        assert!(theirs.iter().all(|q| !q.glow), "matte");
        assert!(theirs.iter().map(|q| q.col[0]).sum::<f32>() < mine.iter().map(|q| q.col[0]).sum::<f32>());
        // damage sizes the shot
        let small = compose(&zero, 2, false, 20.0, 0.0, 0.0, false);
        let big = compose(&zero, 2, false, 1500.0, 0.0, 0.0, false);
        assert!(extent(&big).1 - extent(&big).0 > extent(&small).1 - extent(&small).0);
    }
}
