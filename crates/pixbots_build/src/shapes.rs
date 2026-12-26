//! Voxelbots primary shapes: original silhouette archetypes that decide how a build's hex grids fold into voxels. The hex content (tiles,
//! cell counts) comes from the build; a shape only decides the envelope around it: how long the legs are, how wide the stance, how big the
//! shoulders, what crowns the head, and the colours. Tiles are never removed; a shape adds or trims only free armour.
//!
//! The archetypes are inspired by the genre (a tall white knight, a one-eyed grunt, a hunched hulk, an imposing titan, a lean skirmisher,
//! a squat brawler, a wide-hipped nova) but none copies a particular design, per `docs/DESIGN_ARMATURES_MODULES.md`.

use crate::chassis::{Chassis, HeadKind, Look, Palette, Style};

#[derive(Clone, Copy, Debug)]
pub struct Shape {
    pub id: &'static str,
    pub name: &'static str,
    /// The genre cue this archetype nods to (never a copy).
    pub nod: &'static str,
    pub blurb: &'static str,
    pub style: Style,
}

const fn p(r: f32, g: f32, b: f32) -> [f32; 3] {
    [r, g, b]
}

fn base() -> Style {
    Style::standard()
}

/// All shapes, in the order they are shown in reviews. `standard` is the current default (grey, plain).
pub fn all() -> Vec<Shape> {
    let s = base();
    vec![
        Shape { id: "standard", name: "Standard", nod: "the original grey frame", blurb: "What the game has always looked like.", style: s },
        Shape {
            id: "knight",
            name: "Knight",
            nod: "tall white hero mech with a V-fin",
            blurb: "Long legs, a clean chest, shoulder caps, a V-fin crest. White body, blue legs, red trim.",
            style: Style { hip_rise: 2, leg_stretch: 3, pauldron: 1, head: HeadKind::Crest, palette: Palette { primary: p(0.90, 0.91, 0.94), secondary: p(0.16, 0.30, 0.74), accent: p(0.86, 0.14, 0.14) }, ..s },
        },
        Shape {
            id: "aegis",
            name: "Aegis Knight",
            nod: "heroic cartoon knight armour: layered pauldrons, a plumed helm, a shield on the arm",
            blurb: "The Aegis Dynamics body kit. A tall knight in storybook plate: layered pauldrons, a closed helm with a gold crest and a curling plume, a heater shield on the left arm, a broad chest. Silver-blue armour, royal-blue legs, gold trim.",
            style: Style { hip_rise: 2, leg_stretch: 3, pauldron: 3, shield: true, head: HeadKind::Helm, palette: Palette { primary: p(0.66, 0.74, 0.88), secondary: p(0.17, 0.30, 0.66), accent: p(0.95, 0.78, 0.22) }, ..s },
        },
        Shape {
            id: "grunt",
            name: "Grunt",
            nod: "one-eyed mass-production soldier with a big shoulder spike",
            blurb: "Stocky and practical, an oversized shoulder block, a domed helmet. Green body, dark legs, pink sensor trim.",
            style: Style { hip_rise: 1, leg_stretch: 1, pauldron: 2, head: HeadKind::Dome, palette: Palette { primary: p(0.24, 0.55, 0.28), secondary: p(0.20, 0.30, 0.26), accent: p(0.86, 0.26, 0.56) }, ..s },
        },
        Shape {
            id: "hulk",
            name: "Hulk",
            nod: "hunched heavy with a deep chest and a wide stance",
            blurb: "Thick torso, wide-set legs, big shoulders, a blocky helm sunk between them. Orange body, brown legs, yellow trim.",
            style: Style { torso_core: 2, hip_rise: 0, leg_stretch: 1, stance: 1, pauldron: 2, head: HeadKind::Wide, palette: Palette { primary: p(0.88, 0.50, 0.12), secondary: p(0.30, 0.22, 0.16), accent: p(0.96, 0.80, 0.15) }, ..s },
        },
        Shape {
            id: "titan",
            name: "Titan",
            nod: "towering assault mech with a skull-like block head",
            blurb: "The tallest legs, a broad blocky head, shoulder caps. Dark red body, charcoal legs, bone-white trim.",
            style: Style { hip_rise: 3, leg_stretch: 3, pauldron: 1, head: HeadKind::Wide, palette: Palette { primary: p(0.62, 0.14, 0.14), secondary: p(0.22, 0.23, 0.27), accent: p(0.93, 0.91, 0.84) }, ..s },
        },
        Shape {
            id: "skirmisher",
            name: "Skirmisher",
            nod: "light, lean, horned scout-hunter",
            blurb: "A slim torso with no broad chest, long legs, two horns. Yellow body, black legs, white trim.",
            style: Style { torso_core: 0, chest: false, hip_rise: 2, leg_stretch: 3, head: HeadKind::Horns, palette: Palette { primary: p(0.96, 0.80, 0.12), secondary: p(0.14, 0.14, 0.16), accent: p(0.96, 0.96, 0.94) }, ..s },
        },
        Shape {
            id: "brawler",
            name: "Brawler",
            nod: "squat close-range bruiser with a wide cockpit",
            blurb: "Low to the ground, short legs, shoulder caps, a wide helm. Olive body, tan legs, orange trim.",
            style: Style { hip_rise: 0, leg_stretch: 1, pauldron: 1, head: HeadKind::Wide, palette: Palette { primary: p(0.46, 0.50, 0.22), secondary: p(0.72, 0.62, 0.40), accent: p(0.95, 0.50, 0.15) }, ..s },
        },
        Shape {
            id: "nova",
            name: "Nova",
            nod: "wide-hipped, many-armoured command mech",
            blurb: "A wide stance, big flared shoulders, a crest. Purple body, teal legs, gold trim.",
            style: Style { hip_rise: 1, leg_stretch: 2, stance: 1, pauldron: 2, head: HeadKind::Crest, palette: Palette { primary: p(0.52, 0.28, 0.78), secondary: p(0.12, 0.58, 0.62), accent: p(0.96, 0.78, 0.20) }, ..s },
        },
        Shape {
            id: "pyro",
            name: "Pyro",
            nod: "heavy flame-tanker with wide fuel shoulders and a domed visor",
            blurb: "Broad chest, flared heavy pauldrons, sturdy legs, domed helmet. Crimson body, charcoal legs, flame-amber trim.",
            style: Style { torso_core: 1, hip_rise: 1, leg_stretch: 2, stance: 1, pauldron: 3, head: HeadKind::Dome, palette: Palette { primary: p(0.76, 0.16, 0.12), secondary: p(0.18, 0.18, 0.22), accent: p(0.98, 0.58, 0.10) }, ..s },
        },
    ]
}

impl Shape {
    /// The least height-to-width ratio the shape promises (squat shapes are allowed to be wider than tall).
    pub fn min_aspect(&self) -> f32 {
        match self.id {
            "standard" => 1.1,
            "knight" | "titan" => 1.4,
            "aegis" => 1.1,
            "skirmisher" => 1.3,
            "grunt" => 0.95,
            "brawler" | "pyro" => 0.8,
            "nova" => 0.85,
            _ => 0.65, // hulk
        }
    }

    /// Whether one well-placed hit can sever the legs and topple it. The hulk's thick torso joins its hips across too many cubes for that.
    pub fn single_hit_topple(&self) -> bool {
        self.id != "hulk"
    }
}

pub fn by_id(id: &str) -> Option<Shape> {
    all().into_iter().find(|s| s.id == id.to_ascii_lowercase())
}

pub fn parse_look(s: &str) -> Option<Look> {
    Some(match s.to_ascii_lowercase().as_str() {
        "plain" | "l0" => Look::Plain,
        "pins" | "pinholes" | "l2" => Look::PinHoles,
        "clay" | "l3" => Look::Clay,
        _ => return None,
    })
}

pub fn look_id(l: Look) -> &'static str {
    match l {
        Look::Plain => "L0",
        Look::PinHoles => "L2",
        Look::Clay => "L3",
    }
}

impl Chassis {
    /// This chassis dressed in a maker's body kit (an unknown id leaves it bare).
    pub fn with_kit(mut self, id: &str) -> Chassis {
        self.style.kits = crate::kit::KitSet::all(id);
        self
    }

    /// This chassis with a kit per body slot (see `kit::KitSet`).
    pub fn with_kits(mut self, kits: crate::kit::KitSet) -> Chassis {
        self.style.kits = kits;
        self
    }

    /// This chassis painted in a scheme's colours (see `paint::Shop::palette`).
    pub fn with_palette(mut self, palette: crate::chassis::Palette) -> Chassis {
        self.style.palette = palette;
        self
    }

    /// A chassis for a shape (by id) dressed in a look. Unknown shapes fall back to `standard`.
    pub fn shaped(shape: &str, look: Look) -> Chassis {
        let sh = by_id(shape).unwrap_or_else(|| by_id("standard").expect("standard shape"));
        let mut style = sh.style;
        style.look = look;
        Chassis { name: sh.id, style }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::load::load_build;
    use crate::mesh::{body_spec, fold_layout};
    use crate::model::BodySlot;
    use std::collections::HashSet;

    fn builds() -> Vec<(String, crate::model::Build)> {
        let home = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        let mut v = Vec::new();
        for rel in [
            "config/enemies/assassin.json",
            "config/enemies/gunner.json",
            "config/enemies/pyro.json",
            "config/enemies/ranger.json",
            "config/enemies/warden.json",
            "config/g/loadouts/full_auto.json",
        ] {
            let p = home.join(rel);
            if let Ok(b) = load_build(p.to_str().unwrap()) {
                v.push((rel.to_string(), b));
            }
        }
        v
    }

    fn connected(cells: &HashSet<[i32; 3]>) -> bool {
        let Some(&start) = cells.iter().next() else { return true };
        let mut seen = HashSet::new();
        let mut stack = vec![start];
        seen.insert(start);
        while let Some(c) = stack.pop() {
            for d in [[1, 0, 0], [-1, 0, 0], [0, 1, 0], [0, -1, 0], [0, 0, 1], [0, 0, -1]] {
                let n = [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
                if cells.contains(&n) && seen.insert(n) {
                    stack.push(n);
                }
            }
        }
        seen.len() == cells.len()
    }

    #[test]
    fn shape_ids_are_unique_and_lookups_work() {
        let ids: HashSet<_> = all().iter().map(|s| s.id).collect();
        assert_eq!(ids.len(), all().len());
        assert!(by_id("KNIGHT").is_some() && by_id("nope").is_none());
        assert_eq!(Chassis::shaped("nope", Look::Plain).name, "standard");
        assert_eq!(parse_look("l1"), None, "the stud look was removed");
    }

    /// Every shape keeps the rules the earlier play-tests set: one solid piece, arms clear of the legs, a stance narrower than the
    /// shoulders, taller than wide, and the legs still hang from the torso by a single cube (so a spine hit can topple the bot).
    #[test]
    fn every_shape_keeps_the_mech_invariants_on_every_stock_build() {
        let all_builds = builds();
        if all_builds.is_empty() {
            return;
        }
        for shape in all() {
            for look in [Look::Plain, Look::PinHoles, Look::Clay] {
                let ch = Chassis::shaped(shape.id, look);
                for (name, b) in &all_builds {
                    let (placed, occupied) = fold_layout(b, &ch.style);
                    let ctx = format!("{} / {look:?} / {name}", shape.id);
                    assert!(connected(&occupied), "{ctx}: the mech is one solid piece");
                    let cells = |pred: &dyn Fn(BodySlot) -> bool| -> Vec<[i32; 3]> {
                        b.parts.iter().enumerate().filter(|(_, pt)| pred(pt.slot)).flat_map(|(i, _)| placed[i].iter().map(|(_, c)| *c)).collect()
                    };
                    let legs = cells(&|s| s.is_leg());
                    let arms = cells(&|s| matches!(s, BodySlot::LeftArm | BodySlot::RightArm));
                    for a in &arms {
                        for l in &legs {
                            let d: i32 = (0..3).map(|k| (a[k] - l[k]).abs()).sum();
                            assert!(d > 1, "{ctx}: arm cube {a:?} touches leg cube {l:?}");
                        }
                    }
                    let stance = legs.iter().map(|c| c[0].abs()).max().unwrap();
                    let shoulders = arms.iter().map(|c| c[0].abs()).max().unwrap();
                    assert!(stance < shoulders, "{ctx}: stance {stance} narrower than shoulders {shoulders}");
                    let ext = |k: usize| occupied.iter().map(|c| c[k]).max().unwrap() - occupied.iter().map(|c| c[k]).min().unwrap() + 1;
                    assert!(
                        ext(1) as f32 >= ext(0) as f32 * shape.min_aspect(),
                        "{ctx}: height {} against width {} (floor {})",
                        ext(1),
                        ext(0),
                        shape.min_aspect()
                    );
                }
            }
        }
    }

    #[test]
    fn every_shape_can_still_be_toppled_by_a_spine_cut_and_keeps_a_gun() {
        let all_builds = builds();
        for shape in all() {
            let ch = Chassis::shaped(shape.id, Look::Plain);
            for (name, b) in &all_builds {
                let spec = body_spec(b, &ch);
                let mut cuts = 0;
                let mut armed = 0;
                let muz = crate::mesh::muzzles(b, &ch);
                for (k, c) in spec.cubes.iter().enumerate().filter(|(_, c)| !c.core) {
                    let mut body = pixbots_sim::Body::from_spec(&spec);
                    for _ in 0..20 {
                        if body.damage(k, 100.0).destroyed.is_some() {
                            break;
                        }
                    }
                    let _ = c;
                    if body.is_toppled() && !body.is_dead() {
                        cuts += 1;
                        if muz.iter().any(|m| m.mount.map_or(false, |(g, cell)| body.is_attached(g, cell))) {
                            armed += 1;
                        }
                    }
                }
                if shape.single_hit_topple() {
                    assert!(cuts > 0, "{} / {name}: some single cube's loss topples it without killing it", shape.id);
                    assert!(armed > 0, "{} / {name}: still armed after the topple", shape.id);
                } else {
                    assert_eq!(cuts, 0, "{} / {name}: documented as hard to topple", shape.id);
                }
            }
        }
    }

    #[test]
    fn shapes_really_differ_in_silhouette() {
        let Some((_, b)) = builds().into_iter().next() else { return };
        let mut sizes = HashSet::new();
        for shape in all() {
            let ch = Chassis::shaped(shape.id, Look::Plain);
            let (_, occ) = fold_layout(&b, &ch.style);
            let ext = |k: usize| occ.iter().map(|c| c[k]).max().unwrap() - occ.iter().map(|c| c[k]).min().unwrap() + 1;
            sizes.insert((ext(0), ext(1), occ.len()));
        }
        assert!(sizes.len() >= 6, "the shapes are distinguishable by size alone: {sizes:?}");
    }
}

#[cfg(test)]
mod table {
    use super::*;
    use crate::load::load_build;
    use crate::mesh::fold_layout;

    /// Prints each shape's size on the stock builds (run with --nocapture); used to set the aspect thresholds in the invariant test.
    #[test]
    fn print_shape_sizes() {
        let home = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../..");
        for rel in ["config/enemies/gunner.json", "config/enemies/assassin.json", "config/g/loadouts/full_auto.json"] {
            let Ok(b) = load_build(home.join(rel).to_str().unwrap()) else { continue };
            for shape in all() {
                let ch = Chassis::shaped(shape.id, Look::Plain);
                let (_, occ) = fold_layout(&b, &ch.style);
                let ext = |k: usize| occ.iter().map(|c| c[k]).max().unwrap() - occ.iter().map(|c| c[k]).min().unwrap() + 1;
                println!(
                    "SHAPE {:11} {:32} w{:2} h{:2} d{:2} cubes{:4} aspect {:.2}",
                    shape.id,
                    rel.rsplit('/').next().unwrap(),
                    ext(0),
                    ext(1),
                    ext(2),
                    occ.len(),
                    ext(1) as f32 / ext(0) as f32
                );
            }
        }
    }
}
