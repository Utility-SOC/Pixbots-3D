//! What the vehicles look like (`pixbots_sim::vehicle`): little box models in the vehicle's own frame (front toward -Z, +Y up, its position at
//! the origin), drawn like the drones. The enemy's are gunmetal with red trim, the player's side white and blue, so a friendly air strike is
//! never mistaken for an enemy one. A vehicle flashes white for a moment when it is hit.
//!
//! | kind | model |
//! |---|---|
//! | tank | a low hull on two tracks, a turret that turns on its own and a long gun |
//! | gunship | a fat cabin with a glass nose, a tail boom and fin, skids, rocket pods, a spinning two-blade rotor |
//! | fighter-bomber | a long fuselage on swept wings, twin fins, a glowing engine |

use crate::shotmodels::Part;
use pixbots_sim::vehicle::{Vehicle, VehicleKind};

type V3 = [f32; 3];

fn p(c: V3, size: V3, col: V3) -> Part {
    Part { c, size, roll: 0.0, yaw: 0.0, col, glow: false }
}

/// The model of `v` at time `t` (seconds; spins its rotor).
pub fn parts(v: &Vehicle, t: f32) -> Vec<Part> {
    let enemy = v.team != 0;
    let body: V3 = if enemy { [0.30, 0.32, 0.30] } else { [0.86, 0.88, 0.92] };
    let dark: V3 = if enemy { [0.14, 0.15, 0.14] } else { [0.30, 0.34, 0.42] };
    let trim: V3 = if enemy { [0.80, 0.16, 0.12] } else { [0.20, 0.50, 1.0] };
    let glass: V3 = if enemy { [1.0, 0.45, 0.25] } else { [0.45, 0.85, 1.0] };
    let mut out = Vec::new();
    match v.kind {
        VehicleKind::Tank => {
            let base = -v.kind_altitude();
            // tracks and hull
            for s in [-1.0f32, 1.0] {
                out.push(p([s * 9.0, base + 2.5, 0.0], [4.5, 5.0, 26.0], dark));
                // road wheels show as pale bands on the tracks, rolling with the time
                for k in 0..5 {
                    let z = -10.0 + k as f32 * 5.0 + (t * 3.0).rem_euclid(5.0) - 2.5;
                    out.push(p([s * 11.3, base + 2.5, z.clamp(-12.0, 12.0)], [0.4, 3.2, 1.2], [0.45, 0.45, 0.42]));
                }
            }
            out.push(p([0.0, base + 5.5, 0.0], [14.0, 5.0, 24.0], body));
            out.push(p([0.0, base + 5.6, -11.5], [13.0, 3.0, 2.0], trim));
            // the turret and gun, turned on their own
            let r = v.aim - v.yaw;
            let dir = [r.sin(), 0.0, -r.cos()];
            let tc = [0.0, base + 9.6, 1.0];
            out.push(Part { c: tc, size: [9.0, 3.6, 10.0], roll: 0.0, yaw: -r, col: body, glow: false });
            out.push(Part { c: [tc[0], tc[1] + 2.2, tc[2]], size: [2.0, 1.0, 2.0], roll: 0.0, yaw: -r, col: trim, glow: false });
            out.push(Part { c: [tc[0] + dir[0] * 10.0, tc[1] + 0.3, tc[2] + dir[2] * 10.0], size: [1.4, 1.4, 13.0], roll: 0.0, yaw: -r, col: dark, glow: false });
        }
        VehicleKind::Helicopter => {
            out.push(p([0.0, 0.0, 0.0], [7.0, 6.0, 13.0], body));
            out.push(Part { c: [0.0, -0.4, -7.0], size: [5.4, 4.0, 3.0], roll: 0.0, yaw: 0.0, col: glass, glow: true });
            out.push(p([0.0, 1.0, 12.0], [2.0, 2.0, 13.0], body));
            out.push(p([0.0, 3.6, 18.0], [0.8, 6.0, 3.0], trim));
            // tail rotor
            out.push(Part { c: [1.0, 2.8, 18.5], size: [0.3, 5.5, 0.6], roll: t * 30.0, yaw: 0.0, col: dark, glow: false });
            // skids
            for s in [-1.0f32, 1.0] {
                out.push(p([s * 3.5, -4.4, 0.0], [0.6, 0.6, 12.0], dark));
                out.push(p([s * 3.5, -3.6, -2.0], [0.5, 1.6, 0.5], dark));
                out.push(p([s * 3.5, -3.6, 2.5], [0.5, 1.6, 0.5], dark));
                // rocket pods on stub wings
                out.push(p([s * 5.2, -0.8, -0.5], [3.4, 0.5, 2.0], body));
                out.push(p([s * 7.0, -1.6, -1.0], [1.6, 1.6, 4.5], dark));
                out.push(Part { c: [s * 7.0, -1.6, -3.4], size: [1.2, 1.2, 0.4], roll: 0.0, yaw: 0.0, col: trim, glow: true });
            }
            // the mast and the rotor: two long blades, turning fast
            out.push(p([0.0, 3.8, 0.0], [1.0, 2.0, 1.0], dark));
            let spin = t * 22.0;
            for k in 0..2 {
                out.push(Part { c: [0.0, 4.9, 0.0], size: [0.9, 0.25, 34.0], roll: 0.0, yaw: spin + k as f32 * std::f32::consts::FRAC_PI_2, col: dark, glow: false });
            }
        }
        VehicleKind::Bomber => {
            out.push(p([0.0, 0.0, 0.0], [3.6, 3.2, 26.0], body));
            out.push(Part { c: [0.0, 1.3, -8.0], size: [2.4, 1.6, 5.0], roll: 0.0, yaw: 0.0, col: glass, glow: true });
            out.push(p([0.0, 0.0, -13.5], [2.0, 2.0, 2.0], trim));
            for s in [-1.0f32, 1.0] {
                // swept wings, a stripe at each tip, a bomb bay under each
                out.push(Part { c: [s * 8.0, -0.2, 2.5], size: [14.0, 0.7, 6.5], roll: 0.0, yaw: s * 0.42, col: body, glow: false });
                out.push(Part { c: [s * 13.6, -0.1, 5.0], size: [2.6, 0.8, 4.0], roll: 0.0, yaw: s * 0.42, col: trim, glow: false });
                out.push(p([s * 4.6, -1.6, 2.0], [1.4, 1.4, 5.0], dark));
                // twin fins
                out.push(Part { c: [s * 1.6, 3.0, 11.0], size: [0.5, 4.5, 4.0], roll: s * 0.25, yaw: 0.0, col: body, glow: false });
                out.push(Part { c: [s * 3.6, 0.2, 11.5], size: [5.0, 0.5, 3.0], roll: 0.0, yaw: s * 0.3, col: body, glow: false });
            }
            // the engine burns brighter as it flickers
            let f = 0.85 + 0.15 * (t * 37.0).sin();
            out.push(Part { c: [0.0, 0.0, 13.4], size: [2.6 * f, 2.6 * f, 1.2], roll: 0.0, yaw: 0.0, col: [1.0, 0.55, 0.15], glow: true });
        }
    }
    // a hit: everything flashes white for a few frames
    if v.hurt_age < 0.08 {
        for q in out.iter_mut() {
            q.col = [1.0, 1.0, 1.0];
            q.glow = true;
        }
    }
    out
}

/// How far a vehicle's model reaches from its centre (culling).
pub fn radius(kind: VehicleKind) -> f32 {
    match kind {
        VehicleKind::Tank => 16.0,
        VehicleKind::Helicopter => 20.0,
        VehicleKind::Bomber => 16.0,
    }
}

trait Altitude {
    fn kind_altitude(&self) -> f32;
}

impl Altitude for Vehicle {
    /// The model is drawn about the vehicle's centre; a tank's centre stands this high off the table.
    fn kind_altitude(&self) -> f32 {
        self.kind.stats().altitude
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_a_model_and_a_hit_flashes_it_white() {
        for k in VehicleKind::ALL {
            let mut v = Vehicle::new(k, 1, [0.0, 0.0], 0.0, 10.0, 100.0);
            let a = parts(&v, 0.5);
            assert!(a.len() >= 6, "{k:?}");
            assert!(a.iter().any(|q| q.col == [0.80, 0.16, 0.12]), "{k:?}: the enemy's red trim");
            v.team = 0;
            assert!(parts(&v, 0.5).iter().any(|q| q.col == [0.20, 0.50, 1.0]), "{k:?}: the player's blue");
            v.hurt_age = 0.0;
            assert!(parts(&v, 0.5).iter().all(|q| q.col == [1.0, 1.0, 1.0]));
        }
    }
}
