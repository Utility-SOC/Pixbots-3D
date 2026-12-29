//! The enemy roster. Every enemy is made by one function, `template`, from a *design* (the build it starts as), a wave, and which of its components are upgraded:
//! the five authored builds in `config/enemies/` are only where designs come from today (`design`), so a procedural generator replaces that one function and
//! nothing else here changes. Wave grading (the user, 2026-11-25): wave 1 is all Common components; from wave 2 one component is upgraded, more each wave, until a full
//! set exists by wave 10 (spread over the wave's bots); each upgraded component and every tile on it is raised (`pixbots_build::enemygen::wave_upgrades`).
//! Each role also has a body kit that shows what it is.

use pixbots_build::enemygen::{enemy_for_wave, graded, to_common, upgrade_grade, wave_upgrades};
use pixbots_build::kit::KitSet;
use pixbots_build::{BodySlot, Build};
use pixbots_director::WavePlan;
use pixbots_sim::EnemyTemplate;
use std::collections::HashMap;

/// The roles, in template order.
pub const NAMES: [&str; 5] = ["assassin", "gunner", "pyro", "ranger", "warden"];

/// The body kit that shows a role (makers by what they stand for): the assassin is a Velocity mecha with a Shadow head, the gunner Aegis armour, the pyro Prime
/// construction yellow with hazard stripes, the ranger Farsight (scope and camouflage), the warden Heartwood with Aegis arms and a Keeneye rotodome.
pub fn role_kit(name: &str) -> KitSet {
    KitSet::parse(pixbots_build::tables::role(name).map_or("", |r| r.kit.as_str()))
}

/// Every role's name (the roster the generator makes).
fn names_all() -> Vec<&'static str> {
    pixbots_build::enemydesign::role_names()
}

/// Non-zero: every role's design is made by `pixbots_build::enemydesign` from this seed instead of read from `config/enemies/` (`--procedural-enemies`).
pub static PROCEDURAL: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);

#[cfg(test)]
/// A role's design: today the authored build in `config/enemies/`; the one place a procedural generator takes over. `None` for a missing file (said out loud: it is a
/// broken install, or the game was run from the wrong folder).
#[allow(dead_code)]
pub fn design(name: &str) -> Option<Build> {
    design_in(name, PROCEDURAL.load(std::sync::atomic::Ordering::Relaxed))
}

/// `design` with the procedural seed given (0: the authored file).
pub fn design_in(name: &str, seed: u32) -> Option<Build> {
    if seed != 0 {
        return pixbots_build::enemydesign::design_for(name, seed);
    }
    let path = pixbots_build::modfs::resolve(&format!("config/enemies/{name}.json")).to_string_lossy().to_string();
    match pixbots_build::load_build(&path) {
        Ok(b) => Some(b),
        Err(e) => {
            eprintln!("[enemy] {path}: {e} (run the game from the Pixbots-3D folder)");
            None
        }
    }
}

/// One enemy: its design as it appears in `wave` with the components `upgraded` raised `grade` rarities over Common (`None`: the design as authored, untouched),
/// routed with the wave's stock, with its body, muzzles, mobility, AI and weapons. `rarity_bonus` is the difficulty's (every tile higher still).
pub fn template(name: &str, design: &Build, rarity_bonus: u8, packets: bool, wave: u32, grading: Option<(&[BodySlot], u8)>) -> (Build, EnemyTemplate) {
    let b = match grading {
        Some((slots, grade)) => graded(&to_common(design), slots, grade),
        None => design.clone(),
    };
    let b = b.with_rarity_bonus(rarity_bonus); // spicy tiers: every enemy tile one rarity higher
                                               // from wave 10 (packet mode) the same design is routed again from scratch with a growing stock of amplifiers and reflectors
    let b = if packets { enemy_for_wave(&b, wave) } else { b };
    let (b, mut t) = finish(name, b, packets);
    t.cloak = cloaks(name, wave);
    t.smoke = smokes(name, wave);
    (b, t)
}

/// The support systems a role carries (the enemy side of the player's tiles): (shield as a share of body hit points, a Heal Beacon as (share per pulse, seconds
/// between pulses, radius), a Jammer as (radius, strength)). The five authored roles have none, so the default game is unchanged; the generator's brute, support
/// and jammer have them.
pub fn role_systems(role: &str) -> (f32, Option<(f32, f32, f32)>, Option<(f32, f32)>) {
    pixbots_build::tables::role(role).map_or((0.0, None, None), |r| (r.shield, r.heal, r.jam))
}

/// Whether `role` may appear in `wave` (the role table's `unlock_wave`).
pub fn unlocked(role: &str, wave: u32) -> bool {
    pixbots_build::tables::role(role).is_none_or(|r| wave >= r.unlock_wave)
}

/// A boss of `wave` (P3.2): the generated design at the wave's size, its armour and guns multiplied, standing as tall as `boss_scale` says, never dropping its components.
pub fn boss_template(wave: u32, seed: u32, packets: bool) -> Option<(Build, EnemyTemplate)> {
    let b = pixbots_build::enemydesign::boss_for(wave, seed)?;
    let (b, mut t) = finish("warden", b, packets);
    let hp = pixbots_build::enemydesign::boss_hp(wave);
    for c in t.spec.cubes.iter_mut() {
        c.hp *= hp;
    }
    for m in t.mounts.iter_mut() {
        m.damage *= 1.0 + wave as f32 / 50.0;
    }
    t.boss = true;
    t.scale = pixbots_build::enemydesign::boss_scale(wave);
    t.kit.truncate(12); // a boss's own huge components never drop (the user): it sheds a part of ordinary size and a few tiles, as bosses do
    Some((b, t))
}

/// Assassins carry a Cloak Generator from wave 8 (the user, 2026-11-25: enemies need true stealth): they close in unseen and show themselves to strike.
/// Some roles carry a Smoke Grenade from a wave on (`smoke_from_wave` in `config/tables/enemy_roles.json`).
pub fn smokes(role: &str, wave: u32) -> bool {
    pixbots_build::tables::role(role).is_some_and(|r| r.smoke_from_wave > 0 && wave >= r.smoke_from_wave)
}

pub fn cloaks(role: &str, wave: u32) -> bool {
    pixbots_build::tables::role(role).is_some_and(|r| r.cloak_from_wave > 0 && wave >= r.cloak_from_wave)
}

/// Generated enemies have solid bodies (more cubes, and plate all round) and route their energy better than the flat ones the waves were
/// tuned with: each cube holds this share of its hit points and each gun does this share of its damage, so a wave is as hard as it was
/// (measured 2026-12-29 with the waist and hip bridge, 32 seeds: the starter lasts 9.5 waves, 8.9 before them; it was 0.6 until then).
const SOLID_HP: f32 = 0.45;
const SOLID_GUNS: f32 = 0.8;

/// An enemy from a build that is already routed (the routing is the slow part and does not depend on rarity): its body, muzzles, mobility, AI and weapons.
pub fn finish(name: &str, b: Build, packets: bool) -> (Build, EnemyTemplate) {
    let chassis = pixbots_build::Chassis::standard();
    let mass = pixbots_build::bot_mass(&b, &chassis) as f32;
    let torso = b.part(BodySlot::Torso);
    let cap = pixbots3d_core::torso_capacity(torso.map(|t| t.hexes.len()).unwrap_or(1), torso.map(|t| t.rarity).unwrap_or(0));
    let m = pixbots3d_core::mobility(mass, cap);
    let mut muzzles = pixbots_build::muzzles(&b, &chassis);
    if muzzles.is_empty() {
        muzzles = vec![[0.0f32, 12.0, -4.0].into()];
    }
    let mut mounts = if packets { pixbots_build::shots::mount_specs(&b, &chassis, &pixbots_build::simulate_build(&b)) } else { Vec::new() };
    hold_down(&mut mounts);
    let mut spec = pixbots_build::body_spec(&b, &chassis);
    if torso.is_some_and(pixbots_build::partgen::is_generated) {
        spec.cubes.iter_mut().for_each(|c| c.hp *= SOLID_HP);
        mounts.iter_mut().for_each(|m| m.damage *= SOLID_GUNS);
    }
    let t = EnemyTemplate {
        spec,
        muzzles,
        mobility: pixbots_sim::Mobility { speed: m.speed, accel: m.accel, turn: m.turn },
        ai: crate::ai_for(name),
        kit: b.parts.iter().flat_map(|p| p.tiles.iter()).map(|t| pixbots_sim::LootTile::new(&t.tile_type, t.rarity)).collect(),
        mounts,
        boss: false,
        cloak: false,
        scale: if name.eq_ignore_ascii_case("scout") { 0.78 } else { 1.0 },
        shield: role_systems(name).0,
        heal: role_systems(name).1,
        jam: role_systems(name).2,
        smoke: false,
    };
    (b, t)
}

/// A named character's look: the kit set (with its tier) and the three paint channels (main, limbs, trim).
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    pub kit: KitSet,
    pub scheme: [[f32; 3]; 3],
}

/// The roster the sim and the renderer use: the five base templates first (indices 0 to 4: the War Room plans with these), then this wave's graded variants.
#[derive(Clone, Default)]
pub struct Roster {
    pub designs: Vec<(&'static str, Build)>,
    /// Each design as Common and routed for the wave's band (done once: it is the slow part): graded variants are made from these.
    pub routed: Vec<Build>,
    pub builds: Vec<Build>,
    pub templates: Vec<EnemyTemplate>,
    /// Per template: the role name (for the kit), and the base template it is a variant of (itself for a base one).
    pub roles: Vec<&'static str>,
    pub base_of: Vec<u16>,
    /// Per template: a named character's own look (body kit and its tier, and a paint scheme of three colours), if it has one (P3.12): else the role's kit.
    pub looks: Vec<Option<Look>>,
    pub base_len: usize,
    packets: bool,
    wave: u32,
}

/// Enemy guns keep the compression the whole game had until 2026-12-12: their routed builds make enormous energy, and uncapping the
/// player's weapons must not multiply what comes back by a hundred.
pub fn hold_down(mounts: &mut [pixbots_sim::MountSpec]) {
    let top = pixbots_build::shots::shot_tuning().max_shot_damage;
    for m in mounts {
        m.damage = pixbots_build::shots::soft_with(800.0, (m.damage as f64).min(top)) as f32;
    }
}

impl Roster {
    /// The base roster for `wave`. `graded`: the game's own enemies, all Common components (wave 1); otherwise the designs as authored (screenshots, `--enemy-wave`).
    pub fn load(rarity_bonus: u8, packets: bool, wave: u32, graded: bool) -> Roster {
        Roster::load_with(PROCEDURAL.load(std::sync::atomic::Ordering::Relaxed), rarity_bonus, packets, wave, graded)
    }

    /// `load` with the procedural seed given (0: the authored designs).
    pub fn load_with(seed: u32, rarity_bonus: u8, packets: bool, wave: u32, graded: bool) -> Roster {
        let mut r = Roster { packets, wave, ..Default::default() };
        // the generator also makes the scout and the brute (P2.4); the authored files cover the first five only
        let names: &[&'static str] = if seed != 0 { &names_all() } else { &NAMES };
        for &name in names {
            let Some(d) = design_in(name, seed) else { continue };
            let (b, t) = template(name, &d, rarity_bonus, packets, wave, if graded { Some((&[], 0)) } else { None });
            // (the Common routed build is `b` itself when graded)
            r.routed.push(b.clone());
            println!(
                "[enemy] {name}: {} muzzle(s), {} packet mount(s), full damage {:.0} per volley{}",
                t.muzzles.len(),
                t.mounts.len(),
                t.mounts.iter().map(|m| m.damage).sum::<f32>(),
                if graded { ", all components Common" } else { "" }
            );
            r.base_of.push(r.templates.len() as u16);
            r.roles.push(name);
            r.designs.push((name, d));
            r.builds.push(b);
            r.templates.push(t);
        }
        r.base_len = r.templates.len();
        r
    }

    /// The look of template `k` (None: the role's kit, unpainted).
    pub fn look_of(&self, k: usize) -> Option<&Look> {
        self.looks.get(k).and_then(|l| l.as_ref())
    }

    /// An enemy of role `base` (a template index) with the components `slots` raised `grade` rarities over Common, from the routed Common build: no routing.
    pub fn graded_template(&self, base: usize, slots: &[BodySlot], grade: u8) -> Option<(Build, EnemyTemplate)> {
        let routed = self.routed.get(base)?;
        let (b, mut t) = finish(self.roles[base], graded(routed, slots, grade), self.packets);
        t.cloak = cloaks(self.roles[base], self.wave);
        t.smoke = smokes(self.roles[base], self.wave);
        Some((b, t))
    }

    /// This roster with the variants a plan needs: for every bot of `plan` that has upgraded components in `wave`, a template of its role with those components
    /// raised, and the plan's squads told which template each bot is (`per_bot`). Bots with none keep their role's base template.
    pub fn with_variants(&self, wave: u32, plan: &mut WavePlan) -> Roster {
        let mut r = Roster {
            designs: self.designs.clone(),
            routed: self.routed.clone(),
            builds: self.builds[..self.base_len].to_vec(),
            templates: self.templates[..self.base_len].to_vec(),
            roles: self.roles[..self.base_len].to_vec(),
            base_of: self.base_of[..self.base_len].to_vec(),
            looks: Vec::new(),
            ..self.clone()
        };
        let bots: usize = plan.squads.iter().map(|s| s.count.max(1) as usize).sum();
        let ups = wave_upgrades(wave, bots);
        let grade = upgrade_grade(wave);
        let mut made: HashMap<(u16, u8), u16> = HashMap::new();
        let mut g = 0;
        for sq in plan.squads.iter_mut() {
            let mut per_bot = Vec::new();
            for _ in 0..sq.count.max(1) {
                let slots = &ups[g];
                g += 1;
                let base = (sq.template as usize).min(self.base_len.saturating_sub(1));
                let k = if slots.is_empty() || self.designs.get(base).is_none() {
                    base as u16
                } else {
                    let mask = slots.iter().fold(0u8, |m, s| m | 1 << (*s as u8 - 1));
                    *made.entry((base as u16, mask)).or_insert_with(|| {
                        let (name, _) = &self.designs[base];
                        let (b, t) = finish(name, graded(&self.routed[base], slots, grade), self.packets);
                        r.builds.push(b);
                        r.templates.push(t);
                        r.roles.push(name);
                        r.base_of.push(base as u16);
                        (r.templates.len() - 1) as u16
                    })
                };
                per_bot.push(k);
            }
            sq.per_bot = if per_bot.iter().all(|k| *k == sq.template) { Vec::new() } else { per_bot };
        }
        r
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_director::{SquadPlan, Tactic};

    /// The designs are read from `config/enemies/` relative to the working directory: the tests run from the crate's folder, so go to the repo root once.
    fn in_repo() {
        static ONCE: std::sync::Once = std::sync::Once::new();
        ONCE.call_once(|| std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).unwrap());
    }

    fn plan(counts: &[(u16, u8)]) -> WavePlan {
        WavePlan {
            boss: None,
            wave: 0,
            squads: counts
                .iter()
                .map(|(t, c)| SquadPlan {
                    template: *t,
                    count: *c,
                    tactic: Tactic::Swarm,
                    bearing: 0.0,
                    spread: 10.0,
                    per_bot: Vec::new(),
                    ..Default::default()
                })
                .collect(),
        }
    }

    #[test]
    fn wave_one_is_all_common_and_wave_ten_has_a_full_set_between_its_two_bots() {
        in_repo();
        let base = Roster::load(0, true, 1, true);
        assert_eq!(base.base_len, 5);
        for b in &base.builds {
            assert!(b.parts.iter().all(|p| p.rarity == 0), "a wave 1 enemy has only Common components");
        }
        let mut p1 = plan(&[(1, 1)]);
        let r1 = base.with_variants(1, &mut p1);
        assert_eq!(r1.templates.len(), 5, "no upgrades in wave 1, no variants");
        assert!(p1.squads[0].per_bot.is_empty());
        // wave 10, two bots of different roles: between them every component is upgraded (and each bot has some)
        let mut p10 = plan(&[(1, 1), (3, 1)]);
        let r10 = base.with_variants(10, &mut p10);
        let ids: Vec<u16> = p10.squads.iter().flat_map(|s| s.per_bot.clone()).collect();
        assert_eq!(ids.len(), 2);
        assert!(ids.iter().all(|k| *k as usize >= 5), "both bots are variants: {ids:?}");
        let upgraded = |k: u16| -> Vec<BodySlot> { r10.builds[k as usize].parts.iter().filter(|p| p.rarity >= 3).map(|p| p.slot).collect() };
        let mut all: Vec<BodySlot> = ids.iter().flat_map(|k| upgraded(*k)).collect();
        all.sort_by_key(|s| *s as u8);
        all.dedup();
        assert_eq!(all.len(), 7, "a full set of components is upgraded between the two");
        // the variants remember their role and base template for the kit and for the War Room
        assert_eq!(r10.roles[ids[0] as usize], NAMES[1]);
        assert_eq!(r10.base_of[ids[1] as usize], 3);
    }

    #[test]
    fn variants_are_shared_between_bots_with_the_same_upgrades_and_the_base_roster_is_kept() {
        in_repo();
        let base = Roster::load(0, true, 1, true);
        let mut p = plan(&[(0, 2)]);
        let r = base.with_variants(2, &mut p); // wave 2: one component in the wave, so one bot is a variant and the other stays the base
        assert_eq!(p.squads[0].per_bot.len(), 2);
        assert_eq!(p.squads[0].per_bot.iter().filter(|k| **k == 0).count(), 1, "one bot stays the plain template");
        assert_eq!(r.templates.len(), 6);
        assert_eq!(&r.builds[..5], &base.builds[..], "the base roster is kept as it was");
    }

    #[test]
    fn grading_a_late_wave_does_not_stall_the_game() {
        in_repo();
        let t0 = std::time::Instant::now();
        let base = Roster::load(0, true, 60, true); // the routing, once per band
        let load_ms = t0.elapsed().as_millis();
        let mut p = plan(&[(0, 3), (1, 3), (2, 2), (3, 2)]);
        let t1 = std::time::Instant::now();
        let r = base.with_variants(60, &mut p);
        let variant_ms = t1.elapsed().as_millis();
        eprintln!("GRADETIME load {load_ms} ms, {} variants in {variant_ms} ms", r.templates.len() - r.base_len);
        assert!(r.templates.len() > r.base_len, "late waves have variants");
        assert!(variant_ms < 600, "making a wave's variants must be quick (no routing): {variant_ms} ms");
    }

    #[test]
    fn every_role_has_a_kit_of_its_own() {
        let kits: Vec<String> = NAMES.iter().map(|n| role_kit(n).encode()).collect();
        assert!(kits.iter().all(|k| !k.is_empty()), "{kits:?}");
        let mut u = kits.clone();
        u.sort();
        u.dedup();
        assert_eq!(u.len(), 5, "no two roles look alike: {kits:?}");
        assert!(role_kit("unknown").is_bare());
    }

    #[test]
    fn the_generated_support_roles_carry_systems_and_the_authored_five_do_not() {
        for r in NAMES {
            assert_eq!(role_systems(r), (0.0, None, None), "{r}");
        }
        assert!(role_systems("support").1.is_some() && role_systems("jammer").2.is_some() && role_systems("brute").0 > 0.0);
    }

    #[test]
    fn roles_unlock_one_by_one_from_wave_twelve() {
        assert!(unlocked("gunner", 1) && unlocked("assassin", 1));
        assert!(!unlocked("scout", 11) && unlocked("scout", 12) && !unlocked("jammer", 17) && unlocked("jammer", 18));
    }

    #[test]
    fn assassins_carry_a_cloak_from_wave_eight() {
        assert!(!cloaks("assassin", 7) && cloaks("assassin", 8) && !cloaks("gunner", 30));
    }

    #[test]
    fn the_procedural_roster_loads_every_role_and_fires() {
        let r = Roster::load_with(7, 0, true, 1, true);
        assert_eq!(r.templates.len(), pixbots_build::enemydesign::role_names().len(), "the generator also makes a scout and a brute");
        assert!(r.templates.iter().all(|t| !t.mounts.is_empty() && t.mounts.iter().any(|m| m.damage > 0.0)));
    }
}

/// The AI learns the player (L3): the lessons for a wave, applied to the enemy templates as changes to how they fight, never to their stats. A
/// lesson about range moves each role part of the way, so a sniper stays a sniper and a brawler still brawls.
pub fn apply_lessons(templates: &mut [pixbots_sim::EnemyTemplate], lessons: &[pixbots_director::Lesson]) {
    for t in templates.iter_mut() {
        for l in lessons {
            match l.tweak {
                pixbots_director::Tweak::Range(r) => {
                    let own = t.ai.preferred_range;
                    if r < own || own >= 60.0 {
                        t.ai.preferred_range = own + (r - own) * 0.6;
                    }
                }
                pixbots_director::Tweak::Lead(k) => t.ai.lead = k,
                pixbots_director::Tweak::Chase(b) => t.ai.chase_below = b,
                pixbots_director::Tweak::Mirror(k) => t.ai.mirror = k,
                pixbots_director::Tweak::Focus(r) => t.ai.focus = r,
            }
        }
    }
}

/// The difficulty as the lesson allowance counts it: 0 Easy, 1 the Mediums, 2 the Hards, 3 the top.
pub fn lesson_tier(d: pixbots_sim::Difficulty) -> u8 {
    use pixbots_sim::Difficulty as D;
    match d {
        D::Easy => 0,
        D::Medium | D::SpicyMedium => 1,
        D::Hard | D::SpicyHard => 2,
        D::WhyAreYou => 3,
    }
}

#[cfg(test)]
mod held_down_tests {
    #[test]
    fn enemy_guns_stay_at_the_old_scale_however_much_energy_their_routes_make() {
        std::env::set_current_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../..")).ok(); // the enemies' files, also when this test runs alone
        let r = super::Roster::load_with(0, 0, true, 100, true);
        let most = r.templates.iter().flat_map(|t| t.mounts.iter()).map(|m| m.damage).fold(0.0f32, f32::max);
        assert!(most > 0.0 && most < 8_000.0, "the hardest enemy gun does {most}");
    }
}
