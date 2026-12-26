//! The DIY builder (the user, 2026-11-29): from wave 100, a part is built block by block in 3D, then routed on its hex grid in the garage
//! like any other. Every block is a hex (`pixbots_build::diy`). The slot's plumbing sits on starting blocks that cannot be taken away. Left
//! click places a block on the face under the cursor, right click takes one away (never one that would split the part), M mirrors left and
//! right, the arrow keys or A, D, W, S turn the camera and the wheel zooms, Enter fits the part to the bot, Esc puts the builder away.

use glam::{Mat4, Vec3, Vec4};
use pixbots_build::model::{BodySlot, Part};

/// A block's size in the builder's world (it only sets the camera's scale).
pub const BLOCK: f32 = 4.0;

#[derive(Clone, Debug)]
pub struct Builder {
    pub slot: BodySlot,
    pub blocks: Vec<[i32; 3]>,
    /// The first this many blocks hold the plumbing: they cannot be taken away.
    pub seed_len: usize,
    /// The DIY kit's top rarity.
    pub cap: u8,
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    pub mirror: bool,
    /// The block under the cursor and the face it points out of.
    pub hover: Option<(usize, [i32; 3])>,
    pub message: String,
}

/// What the renderer draws for the builder: each block's centre and colour, where a placed block would go, and the camera.
#[derive(Clone, Debug, Default)]
pub struct BuilderFrame {
    pub blocks: Vec<([f32; 3], [f32; 3])>,
    pub ghost: Option<[f32; 3]>,
    pub eye: [f32; 3],
    pub target: [f32; 3],
    pub lines: Vec<String>,
}

impl Builder {
    /// Open the builder on `slot`: the part already built there, or the slot's starting blocks.
    pub fn new(slot: BodySlot, existing: Option<&Part>, cap: u8) -> Option<Builder> {
        let seed = pixbots_build::diy::seed(slot)?;
        let seed_len = seed.hexes.len();
        let blocks = existing.and_then(|p| p.blocks.clone()).filter(|b| b.len() >= seed_len).unwrap_or_else(|| seed.blocks.clone().unwrap_or_default());
        Some(Builder { slot, blocks, seed_len, cap, yaw: 0.6, pitch: 0.45, dist: 120.0, mirror: true, hover: None, message: String::new() })
    }

    fn centre(&self) -> Vec3 {
        let n = self.blocks.len().max(1) as f32;
        let s = self.blocks.iter().fold([0.0f32; 3], |a, b| [a[0] + b[0] as f32, a[1] + b[1] as f32, a[2] + b[2] as f32]);
        Vec3::new(s[0] / n, s[1] / n, s[2] / n) * BLOCK
    }

    pub fn camera(&self) -> (Vec3, Vec3) {
        let target = self.centre();
        let eye = target + Vec3::new(self.yaw.sin() * self.pitch.cos(), self.pitch.sin(), self.yaw.cos() * self.pitch.cos()) * self.dist;
        (eye, target)
    }

    pub fn view_proj(&self, aspect: f32) -> Mat4 {
        let (eye, target) = self.camera();
        glam::camera::rh::proj::opengl::perspective(40f32.to_radians(), aspect.max(0.1), 1.0, 4000.0)
            * glam::camera::rh::view::look_at_mat4(eye, target, Vec3::Y)
    }

    /// Find the block and face under the screen point (pixels, `size` the window).
    pub fn pick(&mut self, px: [f32; 2], size: (u32, u32)) {
        let (w, h) = (size.0.max(1) as f32, size.1.max(1) as f32);
        let ndc = [px[0] / w * 2.0 - 1.0, 1.0 - px[1] / h * 2.0];
        let inv = self.view_proj(w / h).inverse();
        let near = inv * Vec4::new(ndc[0], ndc[1], -1.0, 1.0);
        let far = inv * Vec4::new(ndc[0], ndc[1], 1.0, 1.0);
        let (o, e) = (near.truncate() / near.w, far.truncate() / far.w);
        let d = (e - o).normalize_or_zero();
        let mut best: Option<(f32, usize, [i32; 3])> = None;
        for (i, b) in self.blocks.iter().enumerate() {
            let c = Vec3::new(b[0] as f32, b[1] as f32, b[2] as f32) * BLOCK;
            let (lo, hi) = (c - Vec3::splat(BLOCK * 0.5), c + Vec3::splat(BLOCK * 0.5));
            if let Some((t, n)) = ray_box(o, d, lo, hi) {
                if best.map_or(true, |(bt, _, _)| t < bt) {
                    best = Some((t, i, n));
                }
            }
        }
        self.hover = best.map(|(_, i, n)| (i, n));
    }

    fn mirrored(&self, c: [i32; 3]) -> [i32; 3] {
        // across the plane through the first block (the reactor or the intake), left to right
        let x0 = self.blocks.first().map_or(0, |b| b[0]);
        [2 * x0 - c[0], c[1], c[2]]
    }

    /// Place a block on the hovered face (and its mirror image). False with a message when it cannot.
    pub fn place(&mut self) -> bool {
        let Some((i, n)) = self.hover else { return false };
        let b = self.blocks[i];
        let c = [b[0] + n[0], b[1] + n[1], b[2] + n[2]];
        let mut add = vec![c];
        if self.mirror {
            let m = self.mirrored(c);
            if m != c {
                add.push(m);
            }
        }
        add.retain(|x| !self.blocks.contains(x));
        let most = pixbots_build::diy::max_blocks(self.slot, self.cap);
        if add.is_empty() {
            return false;
        }
        if self.blocks.len() + add.len() > most {
            self.message = format!("YOUR KIT ALLOWS {most} BLOCKS ON THIS PART");
            return false;
        }
        self.blocks.extend(add);
        self.message.clear();
        true
    }

    /// Take away the hovered block (and its mirror image): never a starting block, never one that would split the part.
    pub fn remove(&mut self) -> bool {
        let Some((i, _)) = self.hover else { return false };
        if i < self.seed_len {
            self.message = "THAT BLOCK HOLDS THE PART'S PLUMBING".into();
            return false;
        }
        let mut gone = vec![self.blocks[i]];
        if self.mirror {
            let m = self.mirrored(self.blocks[i]);
            if let Some(j) = self.blocks.iter().position(|b| *b == m) {
                if j >= self.seed_len {
                    gone.push(m);
                }
            }
        }
        let left: Vec<[i32; 3]> = self.blocks.iter().copied().filter(|b| !gone.contains(b)).collect();
        if !connected(&left, self.seed_len) {
            self.message = "THAT WOULD SPLIT THE PART IN TWO".into();
            return false;
        }
        self.blocks = left;
        self.hover = None;
        self.message.clear();
        true
    }

    /// The part these blocks make.
    pub fn finish(&self) -> Result<Part, String> {
        pixbots_build::diy::make(self.slot, &self.blocks, self.cap)
    }

    pub fn frame(&self) -> BuilderFrame {
        let (eye, target) = self.camera();
        let rarity = pixbots_build::diy::rarity_for(self.slot, self.blocks.len()).min(self.cap);
        let blocks = self
            .blocks
            .iter()
            .enumerate()
            .map(|(i, b)| {
                let c = [b[0] as f32 * BLOCK, b[1] as f32 * BLOCK, b[2] as f32 * BLOCK];
                let col = if i < self.seed_len {
                    [0.30, 0.75, 0.85] // the plumbing's blocks
                } else if self.hover.is_some_and(|(h, _)| h == i) {
                    [0.95, 0.85, 0.45]
                } else {
                    [0.62, 0.64, 0.70]
                };
                (c, col)
            })
            .collect();
        let ghost = self.hover.map(|(i, n)| {
            let b = self.blocks[i];
            [(b[0] + n[0]) as f32 * BLOCK, (b[1] + n[1]) as f32 * BLOCK, (b[2] + n[2]) as f32 * BLOCK]
        });
        let most = pixbots_build::diy::max_blocks(self.slot, self.cap);
        let lines = vec![
            format!("BUILD IT YOURSELF: {}", slot_name(self.slot)),
            format!(
                "{} BLOCKS OF {}   ({} HEXES)   {}",
                self.blocks.len(),
                most,
                self.blocks.len(),
                pixbots_sim::loot::RARITY_NAMES[rarity as usize].to_uppercase()
            ),
            format!("KIT: {}   MIRROR (M): {}", pixbots_build::diy::kit_name(self.cap), if self.mirror { "ON" } else { "OFF" }),
            "LEFT CLICK PLACE   RIGHT CLICK REMOVE   A D W S OR ARROWS TURN   WHEEL ZOOM".into(),
            "ENTER FIT IT TO THE BOT   ESC PUT IT AWAY".into(),
            self.message.clone(),
        ];
        BuilderFrame { blocks, ghost, eye: eye.into(), target: target.into(), lines }
    }
}

fn slot_name(s: BodySlot) -> &'static str {
    match s {
        BodySlot::Torso => "TORSO",
        BodySlot::LeftArm => "LEFT ARM",
        BodySlot::RightArm => "RIGHT ARM",
        BodySlot::LeftLeg => "LEFT LEG",
        BodySlot::RightLeg => "RIGHT LEG",
        BodySlot::Head => "HEAD",
        BodySlot::Backpack => "BACKPACK",
        BodySlot::Drone => "DRONE",
    }
}

/// Every block face-joined, through the others, to one of the first `roots` (the plumbing's blocks, which may stand apart: the torso's
/// reactor and links sit where the stock torso has them).
fn connected(blocks: &[[i32; 3]], roots: usize) -> bool {
    if blocks.is_empty() {
        return true;
    }
    let set: std::collections::HashSet<[i32; 3]> = blocks.iter().copied().collect();
    let mut seen = std::collections::HashSet::new();
    let mut stack: Vec<[i32; 3]> = blocks[..roots.clamp(1, blocks.len())].to_vec();
    while let Some(c) = stack.pop() {
        if !seen.insert(c) {
            continue;
        }
        for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
            let n = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
            if set.contains(&n) && !seen.contains(&n) {
                stack.push(n);
            }
        }
    }
    seen.len() == set.len()
}

/// A ray against a box: the entry distance and the face's outward normal.
fn ray_box(o: Vec3, d: Vec3, lo: Vec3, hi: Vec3) -> Option<(f32, [i32; 3])> {
    let (mut t0, mut t1) = (0.0f32, f32::MAX);
    let mut normal = [0, 0, 0];
    for k in 0..3 {
        let (ok, dk, lk, hk) = (o[k], d[k], lo[k], hi[k]);
        if dk.abs() < 1e-8 {
            if ok < lk || ok > hk {
                return None;
            }
            continue;
        }
        let (mut a, mut b) = ((lk - ok) / dk, (hk - ok) / dk);
        let mut sign = -1;
        if a > b {
            std::mem::swap(&mut a, &mut b);
            sign = 1;
        }
        if a > t0 {
            t0 = a;
            normal = [0, 0, 0];
            normal[k] = sign;
        }
        t1 = t1.min(b);
        if t0 > t1 {
            return None;
        }
    }
    Some((t0, normal))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn place_and_remove_keep_the_part_whole_and_the_plumbing() {
        let mut b = Builder::new(BodySlot::Head, None, 2).unwrap();
        let n0 = b.blocks.len();
        // aim straight down the z axis at the first block from in front: the hit face points at the camera (+z)
        b.yaw = 0.0;
        b.pitch = 0.0;
        b.mirror = false;
        b.hover = Some((0, [0, 0, 1]));
        assert!(b.place());
        assert_eq!(b.blocks.len(), n0 + 1);
        // a starting block cannot go
        b.hover = Some((0, [0, 0, 1]));
        assert!(!b.remove() && b.message.contains("PLUMBING"));
        // the new block can
        b.hover = Some((n0, [0, 0, 1]));
        assert!(b.remove());
        assert_eq!(b.blocks.len(), n0);
        // mirror: a block off to the side comes with its twin
        b.mirror = true;
        b.hover = Some((0, [1, 0, 0]));
        assert!(b.place());
        assert_eq!(b.blocks.len(), n0 + 2, "and its mirror image");
        assert!(b.finish().is_ok());
    }

    #[test]
    fn a_torso_block_can_be_taken_away_though_its_plumbing_stands_apart() {
        let mut b = Builder::new(BodySlot::Torso, None, 2).unwrap();
        b.mirror = false;
        assert!(!connected(&b.blocks, 1), "the torso's plumbing blocks stand apart");
        let n0 = b.blocks.len();
        b.hover = Some((0, [0, 1, 0]));
        assert!(b.place());
        b.hover = Some((n0, [0, 1, 0]));
        assert!(b.remove(), "{}", b.message);
        // a chain off two separate roots: taking out its middle strands the end
        let chain = [[0, 0, 0], [10, 0, 0], [0, 1, 0], [0, 2, 0], [0, 3, 0]];
        assert!(connected(&chain, 2));
        assert!(!connected(&[chain[0], chain[1], chain[2], chain[4]], 2));
        b.blocks = chain.to_vec();
        b.seed_len = 2;
        b.hover = Some((3, [0, 1, 0]));
        assert!(!b.remove() && b.message.contains("SPLIT"));
    }

    #[test]
    fn a_ray_finds_the_face_it_meets() {
        let (t, n) = ray_box(Vec3::new(0.0, 0.0, 10.0), Vec3::new(0.0, 0.0, -1.0), Vec3::splat(-1.0), Vec3::splat(1.0)).unwrap();
        assert!((t - 9.0).abs() < 1e-5 && n == [0, 0, 1]);
        assert!(ray_box(Vec3::new(5.0, 0.0, 10.0), Vec3::new(0.0, 0.0, -1.0), Vec3::splat(-1.0), Vec3::splat(1.0)).is_none());
    }
}
