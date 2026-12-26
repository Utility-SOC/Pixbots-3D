//! What the six companion drones look like (`pixbots_sim::DroneKind`): little models of boxes in the drone's own frame (front toward -Z, +Y up, the drone's
//! position at the origin, about 10 m across). Rotors spin and the spider's legs walk with the time `t`. They share the shot models' `Part` (a box with a
//! centre, size, roll about the front axis, yaw about the vertical, colour and glow), so the renderer draws both the same way.
//!
//! | kind | model |
//! |---|---|
//! | quad-rotor | a gunmetal body on four diagonal arms, a spinning rotor on each, a cyan eye |
//! | hover orb | a faceted silver orb ringed by a spinning violet halo, a bright eye |
//! | spider | a dark body on eight jointed legs that walk, two red eyes |
//! | flyer | a swept-wing starfighter, white and blue, an orange engine glow |
//! | recon plane | a long olive airframe on straight, wide wings, a propeller |
//! | Chinook | a tandem-rotor transport, grey-green, a red cross and a green beacon |

use crate::shotmodels::Part;
use pixbots_sim::DroneKind;

type V3 = [f32; 3];

fn p(c: V3, size: V3, col: V3) -> Part {
    Part { c, size, roll: 0.0, yaw: 0.0, col, glow: false }
}

fn glow(c: V3, size: V3, col: V3) -> Part {
    Part { c, size, roll: 0.0, yaw: 0.0, col, glow: true }
}

fn yawed(mut q: Part, yaw: f32) -> Part {
    q.yaw = yaw;
    q
}

fn rolled(mut q: Part, roll: f32) -> Part {
    q.roll = roll;
    q
}

/// How far (metres) a drone's model reaches from its centre, for culling and the studio.
pub fn radius(kind: DroneKind) -> f32 {
    match kind {
        DroneKind::QuadRotor => 7.0,
        DroneKind::HoverOrb => 4.5,
        DroneKind::Spider => 6.0,
        DroneKind::Flyer => 7.0,
        DroneKind::Recon => 8.0,
        DroneKind::Chinook => 8.5,
    }
}

pub fn parts(kind: DroneKind, t: f32) -> Vec<Part> {
    let metal = [0.42, 0.45, 0.50];
    let dark = [0.16, 0.17, 0.20];
    let mut o: Vec<Part> = Vec::new();
    match kind {
        DroneKind::QuadRotor => {
            o.push(p([0.0, 0.0, 0.0], [3.4, 1.6, 3.4], metal));
            o.push(p([0.0, 0.9, 0.2], [2.2, 0.5, 2.2], dark));
            o.push(glow([0.0, 0.0, -1.8], [1.4, 0.8, 0.3], [0.2, 0.9, 1.0]));
            for (sx, sz) in [(1.0f32, 1.0f32), (-1.0, 1.0), (1.0, -1.0), (-1.0, -1.0)] {
                // an arm along the diagonal, then a motor and a rotor
                let ang = if sx * sz > 0.0 { 0.785 } else { -0.785 };
                o.push(yawed(p([sx * 2.0, 0.0, sz * 2.0], [4.4, 0.45, 0.6], dark), ang));
                o.push(p([sx * 3.6, 0.5, sz * 3.6], [0.9, 0.9, 0.9], metal));
                let spin = t * 26.0 * if sx * sz > 0.0 { 1.0 } else { -1.0 };
                o.push(yawed(p([sx * 3.6, 1.1, sz * 3.6], [4.6, 0.12, 0.45], [0.75, 0.78, 0.82]), spin));
                o.push(yawed(p([sx * 3.6, 1.1, sz * 3.6], [4.6, 0.12, 0.45], [0.75, 0.78, 0.82]), spin + 1.5708));
            }
            o.push(p([0.0, -1.1, 0.0], [1.2, 0.7, 2.0], dark)); // a belly pod (the gun)
        }
        DroneKind::HoverOrb => {
            let silver = [0.72, 0.75, 0.82];
            o.push(p([0.0, 0.0, 0.0], [3.6, 3.6, 3.6], silver));
            o.push(yawed(p([0.0, 0.0, 0.0], [3.6, 3.6, 3.6], [0.62, 0.66, 0.74]), 0.785));
            o.push(rolled(p([0.0, 0.0, 0.0], [3.6, 3.6, 3.6], [0.66, 0.70, 0.78]), 0.785));
            o.push(glow([0.0, 0.2, -1.9], [1.5, 1.5, 0.3], [1.0, 0.95, 0.5]));
            for k in 0..4 {
                let a = t * 3.0 + k as f32 * 0.785;
                o.push(yawed(glow([0.0, 0.0, 0.0], [8.4, 0.35, 0.7], [0.6, 0.35, 1.0]), a));
            }
            o.push(p([0.0, -2.2, 0.0], [1.0, 0.8, 1.0], [0.3, 0.3, 0.36]));
        }
        DroneKind::Spider => {
            o.push(p([0.0, 0.8, 0.0], [3.4, 1.8, 4.2], dark));
            o.push(p([0.0, 1.9, 0.6], [2.2, 0.7, 2.4], [0.28, 0.14, 0.14]));
            o.push(glow([-0.8, 1.0, -2.2], [0.6, 0.6, 0.25], [1.0, 0.15, 0.1]));
            o.push(glow([0.8, 1.0, -2.2], [0.6, 0.6, 0.25], [1.0, 0.15, 0.1]));
            for side in [-1.0f32, 1.0] {
                for (n, z) in [-1.5f32, -0.5, 0.5, 1.5].iter().enumerate() {
                    // each leg reaches out and steps: an alternating swing along the body, and the foot lifts on the swing
                    let ph = t * 9.0 + n as f32 * 1.6 + if side > 0.0 { 3.1416 } else { 0.0 };
                    let sw = ph.sin() * 0.7;
                    let lift = ph.cos().max(0.0) * 0.9;
                    o.push(p([side * 2.6, 0.7 + lift * 0.4, *z + sw * 0.5], [2.2, 0.45, 0.5], metal));
                    o.push(p([side * 3.8, -0.9 + lift * 0.6, *z + sw], [0.5, 2.2, 0.5], metal));
                }
            }
        }
        DroneKind::Flyer => {
            let white = [0.86, 0.88, 0.94];
            let blue = [0.22, 0.38, 0.78];
            o.push(p([0.0, 0.0, 0.0], [1.6, 1.3, 8.0], white));
            o.push(p([0.0, 0.0, -4.6], [0.9, 0.9, 1.6], white)); // the nose
            o.push(glow([0.0, 0.7, -1.6], [1.0, 0.5, 2.0], [0.3, 0.8, 1.0])); // canopy
            for s in [-1.0f32, 1.0] {
                o.push(yawed(p([s * 3.4, -0.1, 1.2], [5.2, 0.3, 2.6], blue), s * -0.55)); // swept wings
                o.push(p([s * 6.2, 0.0, 2.4], [0.4, 0.4, 3.0], white)); // wingtip pods
                o.push(yawed(p([s * 1.2, 1.2, 3.4], [0.25, 2.2, 1.6], blue), 0.0)); // twin tails
                o.push(glow([s * 0.7, 0.0, 4.4], [0.8, 0.8, 0.5], [1.0, 0.55, 0.15]));
                // engines
            }
        }
        DroneKind::Recon => {
            let olive = [0.40, 0.46, 0.28];
            o.push(p([0.0, 0.0, 0.0], [1.2, 1.2, 9.0], olive));
            o.push(p([0.0, 0.6, -1.5], [0.9, 0.7, 2.2], [0.3, 0.5, 0.6])); // a glass bubble
            o.push(p([0.0, 0.1, 0.4], [14.0, 0.25, 1.9], [0.52, 0.58, 0.38])); // the long straight wing
            o.push(p([0.0, 0.1, 4.0], [5.0, 0.2, 1.3], olive)); // tailplane
            o.push(p([0.0, 0.9, 4.0], [0.2, 1.8, 1.3], olive)); // fin
            o.push(p([0.0, 0.0, -4.7], [0.7, 0.7, 0.7], [0.2, 0.2, 0.22]));
            for k in 0..2 {
                o.push(rolled(p([0.0, 0.0, -5.2], [0.3, 3.4, 0.12], [0.1, 0.1, 0.12]), t * 40.0 + k as f32 * 1.5708));
                // the propeller
            }
            o.push(glow([6.4, 0.1, 0.4], [0.3, 0.3, 0.3], [0.9, 0.2, 0.2])); // wingtip lights
            o.push(glow([-6.4, 0.1, 0.4], [0.3, 0.3, 0.3], [0.2, 0.9, 0.3]));
        }
        DroneKind::Chinook => {
            let hull = [0.38, 0.45, 0.36];
            o.push(p([0.0, 0.0, 0.0], [3.4, 2.8, 10.0], hull));
            o.push(p([0.0, 0.5, -5.4], [2.6, 2.2, 1.4], hull)); // the nose
            o.push(glow([0.0, 0.9, -6.1], [2.2, 1.0, 0.25], [0.5, 0.85, 0.95])); // the windscreen
            o.push(p([0.0, 1.9, 4.8], [2.2, 2.4, 1.8], hull)); // the rear pylon
            o.push(p([0.0, 3.0, 4.8], [0.9, 0.9, 0.9], [0.2, 0.2, 0.22]));
            o.push(p([0.0, -1.7, 0.0], [3.0, 0.5, 9.0], [0.25, 0.28, 0.25])); // the belly
            for z in [-3.2f32, 3.8] {
                o.push(p([0.0, 2.0, z], [0.8, 1.0, 0.8], [0.2, 0.2, 0.22]));
                let spin = t * 14.0 * if z < 0.0 { 1.0 } else { -1.0 };
                o.push(yawed(p([0.0, 2.6, z], [10.5, 0.15, 0.8], [0.15, 0.15, 0.17]), spin));
                o.push(yawed(p([0.0, 2.6, z], [10.5, 0.15, 0.8], [0.15, 0.15, 0.17]), spin + 1.5708));
            }
            for s in [-1.0f32, 1.0] {
                o.push(p([s * 1.72, 0.0, 0.5], [0.15, 1.7, 0.5], [0.9, 0.9, 0.9])); // the red cross on each side
                o.push(p([s * 1.72, 0.0, 0.5], [0.15, 0.5, 1.7], [0.9, 0.9, 0.9]));
                o.push(p([s * 1.76, 0.0, 0.5], [0.12, 1.3, 0.35], [0.85, 0.12, 0.12]));
                o.push(p([s * 1.76, 0.0, 0.5], [0.12, 0.35, 1.3], [0.85, 0.12, 0.12]));
                o.push(p([s * 1.5, -2.2, -2.4], [0.5, 0.9, 0.5], dark)); // wheels
                o.push(p([s * 1.5, -2.2, 3.0], [0.5, 0.9, 0.5], dark));
            }
            let beat = (t * 4.0).sin() * 0.5 + 0.5;
            o.push(glow([0.0, 3.1, 0.6], [0.8, 0.5, 0.8], [0.2 + 0.4 * beat, 1.0, 0.3]));
            // the heal beacon
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_finite_model_of_boxes_that_stays_within_its_radius_at_any_moment() {
        for k in DroneKind::ALL {
            for t in [0.0f32, 0.3, 1.7, 9.2] {
                let parts = parts(k, t);
                assert!(parts.len() >= 8, "{k:?}: {} parts", parts.len());
                for q in &parts {
                    assert!(q.c.iter().chain(q.size.iter()).chain(q.col.iter()).all(|x| x.is_finite()), "{k:?}");
                    assert!(q.size.iter().all(|s| *s > 0.0), "{k:?}: a box with no size");
                }
                let reach = parts.iter().map(|q| (q.c[0].powi(2) + q.c[2].powi(2)).sqrt() + q.size[0].max(q.size[2]) * 0.5).fold(0.0f32, f32::max);
                assert!(reach <= radius(k) * 1.6 + 2.0, "{k:?} reaches {reach} against a radius of {}", radius(k));
                assert!(parts.iter().any(|q| q.glow), "{k:?} has a light on it");
            }
        }
    }

    #[test]
    fn the_rotors_spin_and_the_spider_walks_but_the_body_stays_put() {
        let moved = |k: DroneKind| parts(k, 0.0) != parts(k, 0.21);
        for k in [DroneKind::QuadRotor, DroneKind::HoverOrb, DroneKind::Spider, DroneKind::Recon, DroneKind::Chinook] {
            assert!(moved(k), "{k:?} moves with time");
        }
        let (a, b) = (parts(DroneKind::QuadRotor, 0.0), parts(DroneKind::QuadRotor, 0.5));
        assert_eq!(a[0], b[0], "the body does not move");
    }

    #[test]
    fn the_kinds_are_told_apart_by_silhouette() {
        let size = |k: DroneKind| {
            let p = parts(k, 0.0);
            let w = p.iter().map(|q| q.c[0].abs() + q.size[0] * 0.5).fold(0.0f32, f32::max);
            let l = p.iter().map(|q| q.c[2].abs() + q.size[2] * 0.5).fold(0.0f32, f32::max);
            (w, l)
        };
        let (rw, rl) = size(DroneKind::Recon);
        let (ow, ol) = size(DroneKind::HoverOrb);
        assert!(rw > rl && rw > ow * 1.5, "the recon is a wide wing: {rw} {rl} against the orb {ow} {ol}");
        let (_, cl) = size(DroneKind::Chinook);
        assert!(cl > 5.0, "the Chinook is long: {cl}");
        let mut seen: Vec<Vec<Part>> = Vec::new();
        for k in DroneKind::ALL {
            let p = parts(k, 0.0);
            assert!(seen.iter().all(|q| *q != p), "{k:?} duplicates another model");
            seen.push(p);
        }
    }
}
