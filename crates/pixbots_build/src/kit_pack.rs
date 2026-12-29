//! What a maker bolts onto a backpack (the owner, 2026-12-29: a bare slab looked silly; "wings, or addon weapons"): thrusters on every pack, wings,
//! binders, tanks or fins by maker, bigger on rarer packs, and a shoulder cannon or a missile box for each weapon the pack really carries (never a gun
//! that does not fire). Drawing only: nothing here changes what can be hit.

use pixbots_dmath::Det as _;

use crate::kit::{cyl, ell, glow, mirror, rim, Bounds, Rb};
use crate::kit_back::{facing, lay};
use crate::mesh::Vertex;

type V3 = [f32; 3];

/// A weapon the pack carries.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Gun {
    pub kind: GunKind,
    /// The light at its muzzle.
    pub light: V3,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum GunKind {
    Cannon,
    Lance,
    Missiles,
}

/// Where things go: the pack's own box and what a shoulder gun must clear.
#[derive(Clone, Copy, Debug)]
pub struct Place {
    pub pack: Bounds,
    /// The back of the pack as drawn where the gear sits (its shell stands out past its cubes; see `surface`).
    pub back: f32,
    pub torso: Bounds,
    pub head: Option<Bounds>,
}

/// How far back a dress reaches over (`x`, `y`), looking along z.
fn over(dress: &[Vertex], x: f32, y: f32) -> Option<f32> {
    let hit = |t: &[Vertex; 3]| {
        let [a, b, c] = [t[0].pos, t[1].pos, t[2].pos];
        let area = (b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0]);
        if area.abs() < 1e-6 {
            return None;
        }
        let v = ((x - a[0]) * (c[1] - a[1]) - (y - a[1]) * (c[0] - a[0])) / area;
        let w = ((b[0] - a[0]) * (y - a[1]) - (b[1] - a[1]) * (x - a[0])) / area;
        (v >= 0.0 && w >= 0.0 && v + w <= 1.0).then(|| a[2] + (b[2] - a[2]) * v + (c[2] - a[2]) * w)
    };
    dress.as_chunks::<3>().0.iter().filter_map(hit).max_by(f32::total_cmp)
}

/// Where the back of a dressed pack is, where gear is bolted to it: the middle of six readings, so one proud slot or antenna does not count.
pub fn surface(dress: &[Vertex], pack: &Bounds) -> f32 {
    let at = |t: f32, k: usize| pack.lo[k] + (pack.hi[k] - pack.lo[k]) * t;
    let mut z: Vec<f32> = [0.28, 0.72].iter().flat_map(|x| [0.35, 0.55, 0.75].map(|y| (*x, y))).filter_map(|(x, y)| over(dress, at(x, 0), at(y, 1))).collect();
    z.sort_by(f32::total_cmp);
    z.get(z.len() / 2).copied().unwrap_or(pack.hi[2])
}

/// Triangles that enclose `heart`, each turned to face away from it.
fn hull(o: &mut Vec<Vertex>, tris: &[[V3; 3]], heart: V3, color: V3) {
    for t in tris {
        let away = [0, 1, 2].map(|k| (t[0][k] + t[1][k] + t[2][k]) / 3.0 - heart[k]);
        let normal = facing(*t, away);
        lay(o, t.map(|pos| Vertex { pos, normal, color }), normal);
    }
}

fn mix(a: V3, b: V3, t: f32) -> V3 {
    [0, 1, 2].map(|k| a[k] + (b[k] - a[k]) * t)
}

/// A wing: a flat blade from `root` to `tip` (each its leading and trailing point), thickest `t` along a ridge a third of the way back.
fn wing(o: &mut Vec<Vertex>, root: [V3; 2], tip: [V3; 2], t: f32, colour: V3) {
    let heart = mix(mix(root[0], root[1], 0.4), mix(tip[0], tip[1], 0.4), 0.45);
    let flat = facing([root[0], root[1], tip[0]], [0.0, 0.0, 1.0]);
    let ridge = |edge: [V3; 2], k: f32, thick: f32| {
        let m = mix(edge[0], edge[1], 0.35);
        [0, 1, 2].map(|i| m[i] + flat[i] * k * thick)
    };
    let mut tris = Vec::with_capacity(12);
    for k in [1.0, -1.0] {
        let (r, p) = (ridge(root, k, t), ridge(tip, k, t * 0.35));
        for e in 0..2 {
            tris.push([root[e], r, p]);
            tris.push([root[e], p, tip[e]]);
        }
        tris.push([root[0], root[1], r]);
        tris.push([tip[0], tip[1], p]);
    }
    hull(o, &tris, heart, colour);
}

/// A thruster bell from `a` out to `b`, dark, with its fire showing inside.
fn bell(o: &mut Vec<Vertex>, a: V3, b: V3, r: [f32; 2], metal: V3, fire: V3) {
    const N: usize = 10;
    let along = unit([0, 1, 2].map(|k| b[k] - a[k]));
    let u = unit(cross(along, [1.0, 0.0, 0.0]));
    let w = cross(along, u);
    let ring = |c: V3, r: f32| -> [V3; N] {
        std::array::from_fn(|k| {
            let (s, cs) = (k as f32 / N as f32 * std::f32::consts::TAU).dsin_cos();
            [0, 1, 2].map(|i| c[i] + (u[i] * cs + w[i] * s) * r)
        })
    };
    let (near, far) = (ring(a, r[0]), ring(b, r[1]));
    let heart = mix(a, b, 0.5);
    let sides: Vec<[V3; 3]> = (0..N).flat_map(|k| [[near[k], near[(k + 1) % N], far[(k + 1) % N]], [near[k], far[(k + 1) % N], far[k]]]).collect();
    hull(o, &sides, heart, metal);
    for (r, z, c) in [(r[1], 0.0, metal.map(|x| x * 0.5)), (r[1] * 0.72, 0.06, glow(fire))] {
        let c0 = [0, 1, 2].map(|i| b[i] + along[i] * z);
        let edge = ring(c0, r);
        let cap: Vec<[V3; 3]> = (0..N).map(|k| [c0, edge[k], edge[(k + 1) % N]]).collect();
        hull(o, &cap, a, c);
    }
}

fn cross(a: V3, b: V3) -> V3 {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

fn unit(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    v.map(|x| x / l)
}

/// Thrusters and gun mounts are bare metal whatever the paint: in a bright third colour the thrusters' housing read as a mouth.
const METAL: V3 = [0.13, 0.14, 0.17];

/// The colour of a maker's thruster fire.
fn fire(kit: &str) -> V3 {
    match kit {
        "shadow" => [0.62, 0.35, 1.0],
        "gridwork" | "prime" => [1.0, 0.62, 0.12],
        "heartwood" => [0.55, 1.0, 0.35],
        _ => [0.35, 0.8, 1.0],
    }
}

/// Everything `kit` bolts onto the pack. `col`: trim, main, dark; `rarity` 0 to 4.
pub fn rig(kit: &str, at: &Place, rarity: u8, guns: &[Gun], col: [V3; 3], o: &mut Vec<Vertex>) {
    let [trim, main, dark] = col;
    let s = 0.7 + 0.12 * f32::from(rarity.min(4));
    let b = &at.pack;
    let (cx, w) = ((b.lo[0] + b.hi[0]) * 0.5, ((b.hi[0] - b.lo[0]) * 0.5).clamp(2.5, 6.0));
    let (low, top) = (b.lo[1], b.hi[1]);
    let (tall, z) = ((top - low).max(4.0), at.back);
    let up = |t: f32| low + tall * t;
    // the thrusters look down from under the pack (pointing back they were a pair of eyes)
    let r = (w * 0.24 * s).clamp(0.7, 1.7);
    let (hx, hy, hz) = (w * 0.45, up(0.16), z - r - 0.2);
    Rb::new([cx, hy, hz], [w * 0.45 + r, tall * 0.09, r + 0.5]).r(0.3).col(o, METAL);
    mirror(|sx| bell(o, [cx + sx * hx, hy, hz], [cx + sx * hx * 1.1, hy - tall * 0.09 - 1.0 - r, hz + 0.8], [r * 0.6, r], METAL, fire(kit)));
    // (the wings' roots sink into the shell)
    let p = |sx: f32, x: f32, y: f32, back: f32| [cx + sx * x, y, z - 0.6 + back];
    match kit {
        // two pairs of narrow swept blades
        "velocity" => mirror(|sx| {
            let (a, y) = (w * 0.45, up(0.72));
            wing(o, [p(sx, a, y + 1.4, 0.2), p(sx, a, y - 1.0, 0.6)], [p(sx, a + 7.5 * s, y + 7.0 * s, 3.0), p(sx, a + 7.0 * s, y + 5.6 * s, 3.4)], 0.4, trim);
            wing(o, [p(sx, a, y - 1.0, 0.2), p(sx, a, y - 2.8, 0.5)], [p(sx, a + 6.0 * s, y - 2.6 * s, 3.2), p(sx, a + 5.2 * s, y - 3.6 * s, 3.4)], 0.35, main);
        }),
        // a jet's broad wings with turned-up tips, and a tail fin
        "keeneye" => {
            mirror(|sx| {
                let (a, y) = (w * 0.5, up(0.66));
                let (tip0, tip1) = (p(sx, a + 7.0 * s, y + 0.6, 2.6), p(sx, a + 7.0 * s, y - 1.6, 3.0));
                wing(o, [p(sx, a, y + 2.0, 0.2), p(sx, a, y - 2.4, 0.4)], [tip0, tip1], 0.5, trim);
                wing(o, [tip0, tip1], [p(sx, a + 8.0 * s, y + 3.4 * s, 3.4), p(sx, a + 8.0 * s, y + 2.2 * s, 3.8)], 0.25, main);
            });
            let y = up(0.8);
            hull(o, &fin(cx, [y - 2.0, z], [y + 4.0 * s, z + 3.6 * s], 0.3), [cx, y, z + 1.0], main);
        }
        // folded, faceted wings that hang like a cloak
        "shadow" => mirror(|sx| {
            let (a, y) = (w * 0.35, up(0.9));
            let elbow = p(sx, a + 5.0 * s, y + 2.4 * s, 2.2);
            wing(o, [p(sx, a, y + 0.6, 0.3), p(sx, a, y - 2.6, 0.7)], [elbow, p(sx, a + 4.0 * s, y - 1.8 * s, 2.6)], 0.4, dark);
            wing(
                o,
                [elbow, p(sx, a + 2.6 * s, y - 1.4 * s, 2.4)],
                [p(sx, a + 5.8 * s, y - 8.5 * s, 3.2), p(sx, a + 4.8 * s, y - 7.4 * s, 3.2)],
                0.35,
                rim(dark),
            );
            wing(
                o,
                [p(sx, a + 3.6 * s, y - 0.8 * s, 2.7), p(sx, a + 1.2 * s, y - 1.8 * s, 2.0)],
                [p(sx, a + 3.0 * s, y - 7.0 * s, 3.6), p(sx, a + 2.2 * s, y - 6.0 * s, 3.4)],
                0.3,
                main,
            );
        }),
        // two great flat shields on arms
        "aegis" => mirror(|sx| {
            let (x, y) = (w + 1.9 * s, up(0.55));
            cyl(o, p(sx, w * 0.5, y + 1.0, 0.0), p(sx, x, y + 1.0, 1.2), 0.45, 8, METAL);
            Rb::new(p(sx, x + 0.3, y, 1.4), [0.45, 4.6 * s, 2.3 * s]).r(0.4).rot(sx * -0.35, 0.0, sx * 0.12).col(o, trim);
            Rb::new(p(sx, x + 0.8, y, 1.55), [0.35, 3.0 * s, 1.2 * s]).r(0.3).rot(sx * -0.35, 0.0, sx * 0.12).col(o, main);
        }),
        // propellant tanks, banded and strapped on
        "prime" => mirror(|sx| {
            let (x, r) = (w * 0.62 + 0.9 * s, 1.35 * s);
            let (y0, y1) = (up(0.42), up(0.42) + 7.0 * s);
            let foot = |y: f32| p(sx, x, y, r + 0.3);
            cyl(o, foot(y0), foot(y1), r, 12, trim);
            ell(o, foot(y1), [r, r * 0.7, r], [0.0; 3], false, trim);
            for t in [0.2, 0.7] {
                let y = y0 + (y1 - y0) * t;
                cyl(o, foot(y), foot(y + 0.5), r * 1.07, 12, dark);
            }
            bell(o, foot(y0), foot(y0 - 1.3 * s), [r * 0.5, r * 0.8], METAL, fire(kit));
        }),
        // a sensor mast on one side, steadying fins low on both
        "farsight" => {
            mirror(|sx| {
                let y = up(0.5);
                wing(
                    o,
                    [p(sx, w * 0.6, y + 0.8, 0.3), p(sx, w * 0.6, y - 1.8, 0.4)],
                    [p(sx, w + 4.4 * s, y - 3.4 * s, 2.4), p(sx, w + 3.6 * s, y - 4.8 * s, 2.6)],
                    0.4,
                    main,
                );
            });
            let (x, y) = (w * 0.7, up(0.95));
            cyl(o, p(-1.0, x, y - 2.0, 0.8), p(-1.0, x, y + 5.0 * s, 1.2), 0.3, 8, dark);
            Rb::new(p(-1.0, x, y + 5.4 * s, 1.0), [1.0, 0.8, 1.3]).r(0.3).col(o, trim);
            ell(o, p(-1.0, x, y + 5.4 * s, -0.4), [0.55, 0.55, 0.3], [0.0; 3], false, glow([0.35, 0.8, 1.0]));
        }
        // a rack of loose fins, fanned, with lit edges
        "gridwork" => mirror(|sx| {
            for k in 0..3 {
                let t = k as f32;
                let (a, y) = (w * 0.45, up(0.8) - t * 1.5);
                let (dx, dy) = ([3.4, 5.4, 6.0][k] * s, [7.0, 4.0, 0.6][k] * s);
                let (root, tip) = (p(sx, a, y, 0.5 + t * 0.2), p(sx, a + dx, y + dy, 2.2 + t * 0.3));
                let side = unit([-(tip[1] - root[1]), tip[0] - root[0], 0.0]).map(|v| v * 0.75);
                let off = |c: V3, k: f32| [0, 1, 2].map(|i| c[i] + side[i] * k);
                wing(o, [off(root, 1.0), off(root, -1.0)], [off(tip, 0.8), off(tip, -0.8)], 0.3, trim);
                cyl(o, mix(root, tip, 0.3), mix(root, tip, 0.95), 0.36, 6, glow([1.0, 0.62, 0.12]));
            }
        }),
        // leaves for wings
        _ => mirror(|sx| {
            for (dx, dy, c) in [(5.4, 6.4, main), (6.6, 1.2, trim)] {
                let (a, y) = (w * 0.4, up(0.78) + dy * 0.15 - 0.6);
                let (root, tip) = (p(sx, a, y, 0.4), p(sx, a + dx * s, y + dy * s, 2.8));
                let side = unit([-(tip[1] - root[1]), tip[0] - root[0], 0.0]);
                let belly = mix(root, tip, 0.45);
                let off = |c: V3, k: f32| [0, 1, 2].map(|i| c[i] + side[i] * k);
                wing(o, [off(root, 0.25), off(root, -0.25)], [off(belly, 1.7 * s), off(belly, -1.7 * s)], 0.25, c);
                wing(o, [off(belly, 1.7 * s), off(belly, -1.7 * s)], [off(tip, 0.05), off(tip, -0.05)], 0.25, c);
                cyl(o, root, mix(root, tip, 0.92), 0.2, 6, dark);
            }
        }),
    }
    // the weapons it carries, over the shoulders (the right one first)
    let clear = at.head.map_or(3.2, |h| (h.hi[0] - cx).max(cx - h.lo[0]) + 2.3);
    // at shoulder height, beside the head, on a beam from the pack
    let y = at.torso.hi[1] + 1.5;
    let front = at.torso.lo[2];
    for (gun, sx) in guns.iter().zip([1.0f32, -1.0]) {
        let x = cx + sx * clear.max(2.6);
        let beam = |o: &mut Vec<Vertex>, from: f32| {
            let to = b.lo[2] + 1.5;
            Rb::new([x, y.min(top - 0.6), (from + to) * 0.5], [0.55, 0.55, ((to - from) * 0.5).max(0.6)]).r(0.25).col(o, METAL);
            // and a foot on the shoulder
            Rb::new([x, (y + at.torso.hi[1]) * 0.5 - 0.4, from], [0.6, 1.2, 0.8]).r(0.25).col(o, METAL);
        };
        match gun.kind {
            GunKind::Cannon | GunKind::Lance => {
                let (r, reach) = if gun.kind == GunKind::Lance { (0.75, 5.5) } else { (0.55, 2.8) };
                let mid = (at.torso.lo[2] + at.torso.hi[2]) * 0.5;
                beam(o, mid);
                Rb::new([x, y, mid], [1.05, 1.0, 2.0]).r(0.35).col(o, trim);
                cyl(o, [x, y, mid], [x, y, front - reach], r, 10, METAL);
                cyl(o, [x, y, front - reach * 0.4], [x, y, front - reach * 0.4 - 1.0], r * 1.35, 10, main);
                cyl(o, [x, y, front - reach + 0.1], [x, y, front - reach - 0.15], r * 0.7, 10, glow(gun.light));
            }
            GunKind::Missiles => {
                let (x, y, zf) = (x + sx * 0.5, y + 0.3, (at.torso.lo[2] + at.torso.hi[2]) * 0.5 - 2.0);
                beam(o, zf + 2.0);
                Rb::new([x, y, zf + 2.0], [1.7, 1.4, 2.0]).r(0.3).col(o, trim);
                for (dx, dy) in [(-0.75, -0.6), (0.75, -0.6), (-0.75, 0.6), (0.75, 0.6)] {
                    let c = [x + dx, y + dy];
                    cyl(o, [c[0], c[1], zf + 0.3], [c[0], c[1], zf - 0.12], 0.5, 8, METAL);
                    cyl(o, [c[0], c[1], zf], [c[0], c[1], zf - 0.2], 0.28, 8, glow(gun.light));
                }
            }
        }
    }
}

/// A fin on the middle line: from its root (lower y, z) to its tip.
fn fin(x: f32, root: [f32; 2], tip: [f32; 2], t: f32) -> Vec<[V3; 3]> {
    let [y0, z0] = root;
    let [y1, z1] = tip;
    let side = |sx: f32| [[x + sx * t, y0, z0], [x + sx * t, y0 + 3.0, z0], [x + sx * t * 0.3, y1, z1], [x + sx * t * 0.3, y1 - 1.4, z1 + 0.6]];
    let (a, b) = (side(1.0), side(-1.0));
    let mut out = vec![[a[0], a[1], a[2]], [a[0], a[2], a[3]], [b[0], b[1], b[2]], [b[0], b[2], b[3]]];
    for k in 0..4 {
        let n = (k + 1) % 4;
        out.push([a[k], a[n], b[n]]);
        out.push([a[k], b[n], b[k]]);
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn place() -> Place {
        let of = |lo: V3, hi: V3| Bounds { lo, hi };
        Place {
            pack: of([-5.0, 12.0, 3.0], [5.0, 22.0, 6.0]),
            back: 7.0,
            torso: of([-6.0, 10.0, -3.0], [6.0, 22.0, 3.0]),
            head: Some(of([-2.0, 22.0, -2.0], [2.0, 26.0, 2.0])),
        }
    }

    fn drawn(kit: &str, rarity: u8, guns: &[Gun]) -> Vec<Vertex> {
        let mut o = Vec::new();
        rig(kit, &place(), rarity, guns, [[0.5; 3], [0.4; 3], [0.1; 3]], &mut o);
        o
    }

    #[test]
    fn every_maker_bolts_something_of_its_own_on_and_rarer_packs_wear_more_of_it() {
        let mut seen = Vec::new();
        for k in crate::kit::kits() {
            let (plain, mythic) = (drawn(k.id, 0, &[]), drawn(k.id, 4, &[]));
            assert!(mythic.len() % 3 == 0 && mythic.len() < 9000, "{}: {} vertices", k.id, mythic.len());
            assert!(mythic.iter().all(|v| v.pos.iter().chain(&v.normal).chain(&v.color).all(|x| x.is_finite())), "{}", k.id);
            let span = |v: &[Vertex]| v.iter().map(|v| v.pos[0].abs() + (v.pos[1] - 17.0).abs()).fold(0.0, f32::max);
            assert!(span(&mythic) > span(&plain), "{}: a rarer pack's gear is bigger", k.id);
            // the same on the left and the right, but for Farsight's one mast
            let wide = |s: f32| mythic.iter().map(|v| v.pos[0] * s).fold(0.0, f32::max);
            assert!((wide(1.0) - wide(-1.0)).abs() < 0.2, "{}", k.id);
            let shape = (mythic.len(), (span(&mythic) * 100.0) as i32);
            assert!(!seen.contains(&shape), "{}: its own shape", k.id);
            seen.push(shape);
        }
    }

    #[test]
    fn a_pack_shows_the_weapons_it_carries_and_no_others() {
        let gun = |kind| Gun { kind, light: [1.0, 0.3, 0.2] };
        let ahead = |v: &[Vertex]| v.iter().map(|v| v.pos[2]).fold(f32::MAX, f32::min);
        let bare = drawn("prime", 2, &[]);
        assert!(ahead(&bare) > 0.0, "nothing points forward on a pack with no weapon");
        assert!(ahead(&drawn("prime", 2, &[gun(GunKind::Cannon)])) < -3.0, "a cannon reaches past the chest");
        assert!(ahead(&drawn("prime", 2, &[gun(GunKind::Lance)])) < ahead(&drawn("prime", 2, &[gun(GunKind::Cannon)])));
        let two = drawn("prime", 2, &[gun(GunKind::Missiles), gun(GunKind::Cannon)]);
        assert!(two.len() > drawn("prime", 2, &[gun(GunKind::Missiles)]).len());
    }
}
