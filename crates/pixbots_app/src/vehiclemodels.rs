//! What the vehicles look like (`pixbots_sim::vehicle`): little box models in the vehicle's own frame (front toward -Z, +Y up, its position at
//! the origin), drawn like the drones. The enemy's are gunmetal with red trim, the player's side white and blue, so a friendly air strike is
//! never mistaken for an enemy one. A vehicle flashes white for a moment when it is hit.
//!
//! | kind | model |
//! |---|---|
//! | tank | a low hull on two tracks, a turret that turns on its own and a long gun |
//! | gunship | a fat cabin with a glass nose, a tail boom and fin, skids, rocket pods, a spinning two-blade rotor |
//! | fighter-bomber | a long fuselage on swept wings, twin fins, a glowing engine |
//! | frigate to battleship | a grey hull with a coloured stripe, a raked bow, a bridge with lit windows, funnels, deck turrets that turn on their own (two small on the frigate up to three heavy on the battleship), a wake |
//! | carrier | a wide flight deck with a centre line and landing marks, an island with a mast on the starboard side, parked aircraft, a wake |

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
        VehicleKind::Frigate | VehicleKind::Destroyer | VehicleKind::Cruiser | VehicleKind::Battleship | VehicleKind::Carrier => {
            ship(v, t, body, dark, trim, glass, &mut out)
        }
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
            // long and fat, with a pale muzzle brake: seen from behind the turret it must still read as a gun
            let along = |d: f32| [tc[0] + dir[0] * d, tc[1] + 1.0, tc[2] + dir[2] * d];
            out.push(Part { c: along(15.0), size: [2.2, 2.2, 22.0], roll: 0.0, yaw: -r, col: dark, glow: false });
            out.push(Part { c: along(26.5), size: [3.4, 3.0, 3.0], roll: 0.0, yaw: -r, col: [0.62, 0.62, 0.58], glow: false });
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
                out.push(Part {
                    c: [0.0, 4.9, 0.0],
                    size: [0.9, 0.25, 34.0],
                    roll: 0.0,
                    yaw: spin + k as f32 * std::f32::consts::FRAC_PI_2,
                    col: dark,
                    glow: false,
                });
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
    team_marks(v, &mut out);
    // a hit: everything flashes white for a few frames
    if v.hurt_age < 0.08 {
        for q in out.iter_mut() {
            q.col = [1.0, 1.0, 1.0];
            q.glow = true;
        }
    }
    out
}

/// The sides' colours as seen from the command view: the player's blue, the enemy's red.
pub const OURS: V3 = [0.10, 0.55, 1.0];
pub const THEIRS: V3 = [1.0, 0.16, 0.08];

/// A side's marking. Red reads dark to some eyes, so the red-green profiles mark the enemy in orange.
pub fn team_colour(team: u8) -> V3 {
    match (team, crate::hud::vision()) {
        (0, _) => OURS,
        (_, 1 | 2) => [1.0, 0.62, 0.0],
        _ => THEIRS,
    }
}

/// Broad unlit panels on top, so whose it is reads from high up.
fn team_marks(v: &Vehicle, out: &mut Vec<Part>) {
    let col = team_colour(v.team);
    let mut mark = |c: V3, size: V3, yaw: f32| out.push(Part { c, size, roll: 0.0, yaw, col, glow: true });
    match v.kind {
        VehicleKind::Tank => {
            let base = -v.kind_altitude();
            for s in [-1.0f32, 1.0] {
                mark([s * 9.0, base + 5.2, 0.0], [4.6, 0.4, 24.0], 0.0); // along the tracks
            }
            mark([0.0, base + 11.6, 3.0], [7.0, 0.3, 5.0], v.yaw - v.aim); // on the turret, turning with it
        }
        VehicleKind::Helicopter => {
            mark([0.0, 3.2, 2.5], [7.2, 0.5, 7.0], 0.0);
            mark([0.0, 2.2, 12.0], [2.4, 0.5, 11.0], 0.0);
        }
        VehicleKind::Bomber => {
            for s in [-1.0f32, 1.0] {
                mark([s * 9.0, 0.3, 2.9], [9.0, 0.3, 4.0], s * 0.42);
            }
        }
        k => {
            // a stripe down each edge of the deck (the flight deck on a carrier), and the foredeck
            let [hl, hb] = k.hull();
            let wl = -k.stats().altitude;
            let carrier = k == VehicleKind::Carrier;
            let (top, edge, long) = if carrier { (wl + 9.0 + 1.35, hb * 1.3, hl * 2.0) } else { (wl + 5.0 + 0.15, hb, hl * 1.76) };
            let wide = (hb * 0.4).max(2.0);
            for s in [-1.0f32, 1.0] {
                mark([s * (edge - wide * 0.5), top, if carrier { 0.0 } else { hl * 0.12 }], [wide, 0.3, long], 0.0);
            }
            mark([0.0, top + if carrier { 0.0 } else { 1.0 }, -hl * 0.85], [hb * 1.2, 0.3, hl * 0.3], 0.0);
        }
    }
}

/// How far a vehicle's model reaches from its centre (culling).
pub fn radius(kind: VehicleKind) -> f32 {
    match kind {
        VehicleKind::Tank => 29.0,
        VehicleKind::Helicopter => 20.0,
        VehicleKind::Bomber => 16.0,
        k => k.hull()[0] + 12.0,
    }
}

/// A ship in its own frame (bow toward -Z), its centre at the swell's height: the waterline sits `altitude` below it.
fn ship(v: &Vehicle, t: f32, body: V3, dark: V3, trim: V3, glass: V3, out: &mut Vec<Part>) {
    let kind = v.kind;
    let [hl, hb] = kind.hull();
    let wl = -kind.stats().altitude; // the waterline
    let deck = wl + if kind == VehicleKind::Carrier { 9.0 } else { 5.0 };
    let grey = [body[0] * 1.15, body[1] * 1.15, body[2] * 1.2];
    // the hull: a long box to the deck, a narrower raked bow, a stripe along each side at the waterline
    out.push(p([0.0, (wl + deck) * 0.5, hl * 0.12], [hb * 2.0, deck - wl, hl * 1.76], grey));
    out.push(p([0.0, (wl + deck) * 0.5 + 0.5, -hl * 0.85], [hb * 1.2, deck - wl + 1.0, hl * 0.3], grey));
    out.push(p([0.0, (wl + deck) * 0.5 + 1.0, -hl * 0.99], [hb * 0.5, deck - wl + 2.0, hl * 0.06], grey));
    for s in [-1.0f32, 1.0] {
        out.push(p([s * (hb + 0.05), wl + 1.2, hl * 0.1], [0.3, 1.2, hl * 1.7], trim));
    }
    // a wake behind it, longer the faster it is going
    out.push(p([0.0, wl + 0.2, hl + 8.0], [hb * 1.6, 0.3, 16.0], [0.90, 0.94, 0.97]));
    if kind == VehicleKind::Carrier {
        // the flight deck, wider than the hull, its centre line and landing marks; the island to starboard; parked aircraft
        out.push(p([0.0, deck + 0.6, 0.0], [hb * 2.6, 1.2, hl * 2.0], dark));
        out.push(p([0.0, deck + 1.25, 0.0], [0.6, 0.1, hl * 1.8], [0.92, 0.92, 0.90]));
        for k in 0..6 {
            out.push(p([0.0, deck + 1.25, -hl * 0.8 + k as f32 * hl * 0.32], [hb * 0.9, 0.1, 0.8], [0.95, 0.85, 0.20]));
        }
        out.push(p([hb * 1.0, deck + 7.0, hl * 0.15], [hb * 0.45, 12.0, hl * 0.35], grey));
        out.push(Part { c: [hb * 1.0 - hb * 0.23, deck + 10.0, hl * 0.15], size: [0.3, 1.6, hl * 0.3], roll: 0.0, yaw: 0.0, col: glass, glow: true });
        out.push(p([hb * 1.0, deck + 16.0, hl * 0.15], [0.8, 8.0, 0.8], dark));
        out.push(p([hb * 1.0, deck + 19.0, hl * 0.15], [4.0, 0.6, 0.6], trim));
        for k in 0..4 {
            let z = hl * 0.45 + k as f32 * 9.0 - 10.0;
            out.push(p([-hb * 0.8, deck + 2.2, z], [3.0, 2.0, 8.0], body));
            out.push(p([-hb * 0.8, deck + 2.0, z + 1.0], [9.0, 0.5, 2.5], body));
        }
        return;
    }
    // the bridge with lit windows, a mast, the funnels
    let bz = -hl * 0.15;
    out.push(p([0.0, deck + 4.0, bz], [hb * 1.3, 8.0, hl * 0.28], grey));
    out.push(Part { c: [0.0, deck + 6.5, bz - hl * 0.14 - 0.2], size: [hb * 1.1, 1.4, 0.3], roll: 0.0, yaw: 0.0, col: glass, glow: true });
    out.push(p([0.0, deck + 13.0, bz + 2.0], [0.7, 10.0, 0.7], dark));
    out.push(p([0.0, deck + 16.0, bz + 2.0], [hb * 0.9, 0.5, 0.5], dark));
    let funnels = if matches!(kind, VehicleKind::Battleship | VehicleKind::Cruiser) { 2 } else { 1 };
    for f in 0..funnels {
        let z = hl * 0.15 + f as f32 * hl * 0.2;
        out.push(p([0.0, deck + 6.0, z], [hb * 0.7, 10.0, hl * 0.12], dark));
        out.push(p([0.0, deck + 11.2, z], [hb * 0.72, 0.6, hl * 0.125], trim));
    }
    // the turrets: they lay themselves on the target (the guns' aim against the hull)
    let (n, size): (usize, f32) = match kind {
        VehicleKind::Frigate => (2, 0.8),
        VehicleKind::Destroyer => (3, 0.9),
        VehicleKind::Cruiser => (4, 1.0),
        _ => (3, 1.5),
    };
    let r = v.aim - v.yaw;
    let dir = [r.sin(), -r.cos()];
    for k in 0..n {
        // fore and aft of the bridge
        // (a battleship's stand where `BATTERY_TURRETS` says its shells leave from)
        let z = if k % 2 == 0 { -hl * 0.45 - (k / 2) as f32 * hl * 0.18 } else { hl * 0.45 + (k / 2) as f32 * hl * 0.18 };
        let tc = [0.0, deck + 1.8 * size, z];
        out.push(Part { c: tc, size: [hb * 0.9 * size.min(1.2), 3.2 * size, hb * 0.9 * size.min(1.2)], roll: 0.0, yaw: -r, col: body, glow: false });
        // a battleship's turrets carry three long guns each, with pale muzzles
        let battery = kind == VehicleKind::Battleship;
        if battery {
            for g in [-1.0f32, 0.0, 1.0] {
                let off = [-dir[1] * g * 2.4, dir[0] * g * 2.4];
                for (out_at, long, thick, col) in [(13.0, 18.0, 1.3, dark), (22.5, 1.4, 1.8, trim)] {
                    out.push(Part {
                        c: [tc[0] + dir[0] * out_at + off[0], tc[1] + 0.8, tc[2] + dir[1] * out_at + off[1]],
                        size: [thick, thick, long],
                        roll: 0.0,
                        yaw: -r,
                        col,
                        glow: false,
                    });
                }
            }
            continue;
        }
        for g in [-1.0f32, 1.0] {
            let off = [-dir[1] * g * 0.9 * size, dir[0] * g * 0.9 * size];
            out.push(Part {
                c: [tc[0] + dir[0] * 6.0 * size + off[0], tc[1] + 0.4, tc[2] + dir[1] * 6.0 * size + off[1]],
                size: [0.7 * size, 0.7 * size, 9.0 * size],
                roll: 0.0,
                yaw: -r,
                col: dark,
                glow: false,
            });
        }
    }
    let _ = t;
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
    fn every_vehicle_wears_its_side_s_colour_on_top() {
        for kind in VehicleKind::ALL {
            for (team, col) in [(0, OURS), (1, THEIRS)] {
                let v = Vehicle::new(kind, team, [0.0, 0.0], 0.0, 10.0, 100.0);
                let area: f32 = parts(&v, 0.0).iter().filter(|p| p.col == col).map(|p| p.size[0] * p.size[2]).sum();
                assert!(area > 50.0, "{kind:?} side {team}: {area}");
            }
        }
    }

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
