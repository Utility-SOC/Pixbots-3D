//! A body from front to back (the owner, 2026-12-27: "everything is now flat from front to back"). A build folds into a body one or two cubes
//! deep and the kit is shrink-wrapped onto it, so from the side every bot was a board. Here the finished kit is swelled along the bot's front-to-back
//! axis: a chest and a pack that stand out, calves and thighs with a belly to them, each maker in its own planes or curves.
//!
//! Drawing only. The cubes, what can be hit and the bot's mass come from `fold_layout` and never see this. Nothing moves sideways or up, so the
//! outline from the front stays the hex layout's own, and a leg's pieces stay inside their segment.

use crate::kit::{Bounds, Edges, Face};
use crate::mesh::Vertex;
use crate::model::BodySlot;

type V3 = [f32; 3];

/// How far out a part stands along one way across it: (place from -1 to 1, share of the full depth), straight between the points.
type Line = &'static [(f32, f32)];

/// The swelling of one part.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Swell {
    /// The plane that stays where it is (z).
    keep: f32,
    /// How much deeper the fullest place gets, in front of the plane and behind it (0.5 is half as deep again).
    front: f32,
    back: f32,
    across: Line,
    up: Line,
    /// Light rolls over it (a curve) or each plane catches it by itself.
    curved: bool,
}

const EVEN: Line = &[(-1.0, 1.0), (1.0, 1.0)];
/// Up a pack: it slopes out from the waist, is fullest behind the shoulders and falls away to the top, so it is no upright box.
const PACK: Line = &[(-1.0, 0.0), (-0.35, 1.0), (0.3, 1.0), (1.0, 0.0)];
const PACK_ROUND: Line = &[(-1.0, 0.0), (-0.75, 0.5), (-0.4, 0.88), (0.0, 1.0), (0.4, 0.9), (0.75, 0.55), (1.0, 0.0)];
/// Across a pack: bevelled sides.
const BEVEL: Line = &[(-1.0, 0.45), (-0.5, 1.0), (0.5, 1.0), (1.0, 0.45)];
const BEVEL_ROUND: Line = &[(-1.0, 0.35), (-0.7, 0.75), (-0.35, 0.95), (0.0, 1.0), (0.35, 0.95), (0.7, 0.75), (1.0, 0.35)];
const ROUND: Line = &[(-1.0, 0.1), (-0.8, 0.6), (-0.5, 0.87), (0.0, 1.0), (0.5, 0.87), (0.8, 0.6), (1.0, 0.1)];
const SLAB: Line = &[(-1.0, 0.25), (-0.7, 1.0), (0.7, 1.0), (1.0, 0.25)];
const PANEL: Line = &[(-1.0, 0.15), (-0.45, 1.0), (0.45, 1.0), (1.0, 0.15)];
const RIDGE: Line = &[(-1.0, 0.1), (0.0, 1.0), (1.0, 0.1)];
const FACET: Line = &[(-1.0, 0.1), (-0.3, 1.0), (0.55, 0.7), (1.0, 0.1)];
/// Up a body: a narrow waist, the fullest at the breast, less again at the collar.
const CHEST: Line = &[(-1.0, 0.1), (0.25, 1.0), (0.6, 0.9), (1.0, 0.3)];
const CHEST_ROUND: Line = &[(-1.0, 0.15), (-0.6, 0.55), (-0.2, 0.87), (0.2, 1.0), (0.6, 0.85), (0.85, 0.55), (1.0, 0.3)];
/// Up a limb: a belly a little above the middle.
const LIMB: Line = &[(-1.0, 0.35), (-0.4, 0.85), (0.25, 1.0), (0.7, 0.8), (1.0, 0.35)];

/// The swelling of `slot` as a maker with these edges builds it. `pack`: whether the bot wears a backpack (then the torso's own back stays flat behind it).
pub fn swell_of(edges: Edges, slot: BodySlot, b: &Bounds, pack: bool) -> Option<Swell> {
    let (face, round) = match edges {
        Edges::Cut { face, .. } => (Some(face), false),
        Edges::Tight | Edges::Round => (None, true),
    };
    let sharp = matches!(face, Some(Face::Ridge | Face::Facet));
    let across = match face {
        None => ROUND,
        Some(Face::Slab) => SLAB,
        Some(Face::Panel) => PANEL,
        Some(Face::Ridge) => RIDGE,
        Some(Face::Facet) => FACET,
    };
    // thin parts gain the most: a part three or more cubes deep has a body of its own already
    let deep = (b.hi[2] - b.lo[2]).max(1.0);
    let more = |metres: f32| metres / (deep * 0.5 + 1.0);
    let mid = (b.lo[2] + b.hi[2]) * 0.5;
    let thin = (6.0 / deep).clamp(0.4, 1.0);
    match slot {
        BodySlot::Torso => Some(Swell {
            keep: mid,
            // (Velocity's chest is a narrow keel by design, not a barrel)
            front: more(if face == Some(Face::Ridge) { 1.6 } else { 2.8 }) * thin,
            back: if pack { 0.0 } else { more(1.8) * thin },
            across,
            up: if round { CHEST_ROUND } else { CHEST },
            curved: round,
        }),
        // the pack grows away from the back it hangs on
        BodySlot::Backpack => {
            let own = deep + 1.0;
            Some(Swell {
                keep: b.lo[2],
                front: 0.0,
                back: 3.8 * (4.0 / deep).powi(2).clamp(0.1, 1.0) / own,
                // (a maker of right angles keeps its sides square)
                across: match face {
                    None => BEVEL_ROUND,
                    Some(Face::Slab) => EVEN,
                    Some(_) => BEVEL,
                },
                up: if round { PACK_ROUND } else { PACK },
                curved: round,
            })
        }
        BodySlot::LeftArm | BodySlot::RightArm | BodySlot::LeftLeg | BodySlot::RightLeg => {
            // sharp makers keep slender, faceted limbs; everyone else's are drawn round, however flat their plates
            let k = more(if face == Some(Face::Ridge) { 0.8 } else { 1.5 }) * thin;
            let arm = matches!(slot, BodySlot::LeftArm | BodySlot::RightArm);
            Some(Swell { keep: mid, front: k, back: if arm { k * 0.8 } else { k }, across: if sharp { across } else { ROUND }, up: LIMB, curved: !sharp })
        }
        _ => None,
    }
}

fn read(line: Line, t: f32) -> f32 {
    let t = t.clamp(-1.0, 1.0);
    for w in line.windows(2) {
        let ((a, x), (b, y)) = (w[0], w[1]);
        if t <= b {
            return x + (y - x) * (t - a) / (b - a);
        }
    }
    line.last().map_or(0.0, |l| l.1)
}

/// Split triangles along the plane where `axis` is `at`, so a crease falls on an edge and never across a triangle.
fn split(tris: Vec<[Vertex; 3]>, axis: usize, at: f32) -> Vec<[Vertex; 3]> {
    const NEAR: f32 = 1e-3;
    let mut out = Vec::with_capacity(tris.len() + tris.len() / 4);
    for t in tris {
        let d = [0, 1, 2].map(|k| t[k].pos[axis] - at);
        if d.iter().all(|x| *x >= -NEAR) || d.iter().all(|x| *x <= NEAR) {
            out.push(t);
            continue;
        }
        // the corner that is alone on its side (a corner on the plane goes with the pair)
        let above = d.map(|x| x > NEAR);
        let below = d.map(|x| x < -NEAR);
        let alone = if above.iter().filter(|x| **x).count() == 1 { above } else { below };
        let i = (0..3).find(|&k| alone[k]).unwrap_or(0);
        let (a, b, c) = (t[i], t[(i + 1) % 3], t[(i + 2) % 3]);
        let cut = |p: &Vertex, q: &Vertex| {
            let s = ((at - p.pos[axis]) / (q.pos[axis] - p.pos[axis])).clamp(0.0, 1.0);
            let mix = |x: V3, y: V3| [0, 1, 2].map(|k| x[k] + (y[k] - x[k]) * s);
            let mut v = Vertex { pos: mix(p.pos, q.pos), normal: unit(mix(p.normal, q.normal)), color: p.color };
            v.pos[axis] = at;
            v
        };
        let (ab, ac) = (cut(&a, &b), cut(&a, &c));
        out.push([a, ab, ac]);
        out.push([ab, b, c]);
        out.push([ab, c, ac]);
    }
    out
}

fn unit(v: V3) -> V3 {
    let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
    if l > 1e-6 {
        v.map(|x| x / l)
    } else {
        [0.0, 1.0, 0.0]
    }
}

impl Swell {
    /// How much deeper the part is at (x, y), on the front or the back.
    fn scale(&self, b: &Bounds, p: V3, front: bool) -> f32 {
        let (c, h) = (b.c(), b.h());
        let full = if front { self.front } else { self.back };
        1.0 + full * read(self.across, (p[0] - c[0]) / (h[0] + 0.6)) * read(self.up, (p[1] - c[1]) / (h[1] + 0.6))
    }

    /// Swell a part's kit. `b` is the part's box; the vertices are whole triangles.
    pub fn apply(&self, verts: &mut Vec<Vertex>, b: &Bounds) {
        let (c, h) = (b.c(), b.h());
        let mut tris: Vec<[Vertex; 3]> = verts.as_chunks::<3>().0.to_vec();
        for (axis, line) in [(0usize, self.across), (1, self.up)] {
            for (at, _) in &line[1..line.len() - 1] {
                tris = split(tris, axis, c[axis] + at * (h[axis] + 0.6));
            }
        }
        verts.clear();
        for t in tris {
            let flat = t[0].normal == t[1].normal && t[1].normal == t[2].normal;
            let mut moved = t.map(|v| {
                let rel = v.pos[2] - self.keep;
                let front = rel < 0.0;
                let s = self.scale(b, v.pos, front);
                let mut out = v;
                out.pos[2] = self.keep + rel * s;
                if self.curved {
                    // the surface leans where the swelling grows: carry the normal with it
                    let lean = |axis: usize| {
                        let e = (h[axis] + 0.6) * 0.18;
                        let at = |d: f32| {
                            let mut p = v.pos;
                            p[axis] += d;
                            self.scale(b, p, front)
                        };
                        (at(e) - at(-e)) / (2.0 * e)
                    };
                    let n = v.normal;
                    let nz = n[2] / s;
                    out.normal = unit([n[0] - rel * lean(0) * nz, n[1] - rel * lean(1) * nz, nz]);
                }
                out
            });
            if !self.curved && flat {
                let e = |k: usize| [0, 1, 2].map(|i| moved[k].pos[i] - moved[0].pos[i]);
                let (p, q) = (e(1), e(2));
                let g = [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
                if g.iter().map(|x| x * x).sum::<f32>() > 1e-10 {
                    // (stretched along one axis only, a triangle never turns over)
                    moved.iter_mut().for_each(|v| v.normal = unit(g));
                }
            }
            verts.extend_from_slice(&moved);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::{edges_of, kits, with_edges, Rb};

    const BOX: Bounds = Bounds { lo: [-6.0, 10.0, -2.0], hi: [6.0, 24.0, 2.0] };

    fn depth(v: &[Vertex]) -> f32 {
        let z = v.iter().map(|v| v.pos[2]);
        z.clone().fold(f32::MIN, f32::max) - z.fold(f32::MAX, f32::min)
    }

    #[test]
    fn every_maker_gives_a_thin_body_depth_and_moves_nothing_sideways() {
        for k in kits() {
            let mut v = Vec::new();
            with_edges(edges_of(k.id), || Rb::new(BOX.c(), [6.5, 7.5, 2.8]).r(0.7).col(&mut v, [1.0; 3]));
            let (before, was) = (depth(&v), v.clone());
            swell_of(edges_of(k.id), BodySlot::Torso, &BOX, false).expect("a torso swells").apply(&mut v, &BOX);
            assert!(depth(&v) > before * 1.4, "{}: {before} m deep, then {}", k.id, depth(&v));
            for axis in 0..2 {
                let ends = |v: &[Vertex]| v.iter().fold((f32::MAX, f32::MIN), |(a, b), p| (a.min(p.pos[axis]), b.max(p.pos[axis])));
                let (a, b) = (ends(&was), ends(&v));
                assert!((a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3, "{}: the outline from the front stays", k.id);
            }
        }
    }

    #[test]
    fn swelled_triangles_are_whole_unit_lit_and_face_outward() {
        for k in kits() {
            for slot in [BodySlot::Torso, BodySlot::LeftArm, BodySlot::RightLeg, BodySlot::Backpack] {
                let mut v = Vec::new();
                with_edges(edges_of(k.id), || Rb::new(BOX.c(), [6.5, 7.5, 2.8]).r(0.7).n(5).col(&mut v, [1.0; 3]));
                swell_of(edges_of(k.id), slot, &BOX, true).expect("it swells").apply(&mut v, &BOX);
                assert_eq!(v.len() % 3, 0);
                for t in v.as_chunks::<3>().0 {
                    let e = |a: usize, b: usize| [0, 1, 2].map(|i| t[b].pos[i] - t[a].pos[i]);
                    let (p, q) = (e(0, 1), e(0, 2));
                    let g = [p[1] * q[2] - p[2] * q[1], p[2] * q[0] - p[0] * q[2], p[0] * q[1] - p[1] * q[0]];
                    let n = [0, 1, 2].map(|i| t[0].normal[i] + t[1].normal[i] + t[2].normal[i]);
                    let area = g.iter().map(|x| x * x).sum::<f32>().sqrt();
                    let facing = g[0] * n[0] + g[1] * n[1] + g[2] * n[2];
                    assert!(area < 1e-3 || facing > 0.0, "{} {slot:?}: a triangle is lit from behind", k.id);
                    for p in t {
                        assert!(p.pos.iter().all(|x| x.is_finite()));
                        assert!((p.normal.iter().map(|x| x * x).sum::<f32>() - 1.0).abs() < 0.01);
                    }
                }
            }
        }
    }

    #[test]
    fn a_pack_grows_backward_and_the_body_behind_it_stays_out_of_its_way() {
        let e = edges_of("heartwood");
        let body = swell_of(e, BodySlot::Torso, &BOX, true).expect("a torso swells");
        assert_eq!((body.back, body.front > 0.0), (0.0, true));
        let pack = Bounds { lo: [-6.0, 14.0, 2.0], hi: [6.0, 26.0, 4.0] };
        let mut v = Vec::new();
        Rb::new(pack.c(), [6.0, 6.0, 1.0]).col(&mut v, [1.0; 3]);
        swell_of(e, BodySlot::Backpack, &pack, true).expect("a pack swells").apply(&mut v, &pack);
        let z = |f: fn(f32, f32) -> f32, from: f32| v.iter().map(|v| v.pos[2]).fold(from, f);
        assert!((z(f32::min, 99.0) - 2.0).abs() < 1e-3 && z(f32::max, -99.0) > 5.0);
    }

    #[test]
    fn a_split_keeps_the_surface_and_its_winding() {
        let v = |x: f32, y: f32| Vertex { pos: [x, y, 0.0], normal: [0.0, 0.0, 1.0], color: [1.0; 3] };
        for t in [[v(0.0, 0.0), v(4.0, 0.0), v(0.0, 4.0)], [v(4.0, 0.0), v(0.0, 4.0), v(0.0, 0.0)], [v(1.0, 0.0), v(4.0, 0.0), v(0.0, 4.0)]] {
            let area = |t: &[Vertex; 3]| {
                let (a, b, c) = (t[0].pos, t[1].pos, t[2].pos);
                ((b[0] - a[0]) * (c[1] - a[1]) - (b[1] - a[1]) * (c[0] - a[0])) * 0.5
            };
            let parts = split(vec![t], 0, 1.0);
            assert!(parts.len() > 1 && parts.iter().all(|p| area(p) > -1e-4));
            assert!((parts.iter().map(area).sum::<f32>() - area(&t)).abs() < 1e-3);
        }
    }

    #[test]
    fn a_line_is_read_between_its_points_and_held_past_its_ends() {
        for (t, want) in [(0.0, 1.0), (-3.0, 0.1), (3.0, 0.1), (0.5, 0.55)] {
            assert!((read(RIDGE, t) - want).abs() < 1e-5, "{t}");
        }
    }
}
