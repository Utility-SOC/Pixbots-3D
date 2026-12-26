//! Enemy bots built from real hex grids. The roster is G's demo builds (assassin, gunner, pyro, ranger, warden); as the waves climb, each one is
//! handed a growing stock of amplifiers and reflectors and its routing is rebuilt by the same auto-fill the player uses (`autofill::rebuild`), so
//! a late-wave enemy is the same design with better-routed, better-amplified weapons, never a different bot or a bigger number on a stat sheet.
//! Everything here is a pure function of (build, wave): no randomness, so it replays exactly.

use crate::autofill::{rebuild, StockItem};
use crate::model::{BodySlot, Build};

/// The first wave whose enemies are routed with extra stock (before it they are exactly the designs as authored).
pub const FIRST_WAVE: u32 = 10;
/// Waves per step of the stock: the same enemies are reused inside a band, so the work is done once per band.
pub const BAND: u32 = 5;

/// The band a wave falls in (0 below `FIRST_WAVE`).
pub fn band_of(wave: u32) -> u32 {
    if wave < FIRST_WAVE {
        0
    } else {
        (wave - FIRST_WAVE) / BAND + 1
    }
}

/// The stock an enemy is given in a band: amplifiers grow one per band to a ceiling, their rarity steps up through the game, reflectors come in
/// a few at a time (they are what lets a route wind and so pass more amplifiers).
pub fn stock_for_band(band: u32) -> Vec<StockItem> {
    if band == 0 {
        return Vec::new();
    }
    let amps = band.min(30);
    let rarity = ((band - 1) / 6).min(4) as u8;
    let reflectors = (1 + band / 3).min(10);
    vec![StockItem::new("Amplifier", rarity, amps), StockItem::new("Reflector", 0, reflectors)]
}

/// The enemy `base` as it appears in `wave`: below `FIRST_WAVE` it is untouched; after, its routing is rebuilt from scratch with the band's stock
/// (and it is kept as it was if the rebuild would not make its weapons stronger).
pub fn enemy_for_wave(base: &Build, wave: u32) -> Build {
    let band = band_of(wave);
    if band == 0 {
        return base.clone();
    }
    let routed = rebuild(base, None, &stock_for_band(band), None).build;
    // from the second band on, Splitters come in: more of them and finer as the waves climb (2026-11-28, the user: "higher level enemies
    // should have more/higher level splitters because those are critical to making really mean builds")
    let (n, rarity) = splitters_for_band(band);
    if n == 0 {
        return routed;
    }
    with_splitters(&routed, n, rarity)
}

/// How many Splitters an enemy may fit in a band, and their rarity (the same ladder as the Splitters that drop: uncommon from wave 20, rare
/// from 50, legendary from 100, mythic from 150).
pub fn splitters_for_band(band: u32) -> (usize, u8) {
    if band < 2 {
        return (0, 0);
    }
    let wave = FIRST_WAVE + (band - 1) * BAND;
    let rarity = match wave {
        0..=19 => 0,
        20..=49 => 1,
        50..=99 => 2,
        100..=149 => 3,
        _ => 4,
    };
    (((band / 2) as usize).min(6), rarity)
}

/// The damage a build's weapons deal per second (every mount at full strength): what the Splitter search maximises.
pub fn weapon_dps(build: &Build) -> f64 {
    let f = crate::flow::simulate_build(build);
    crate::shots::previews(build, &f).iter().map(|p| p.damage as f64 * p.rate as f64).sum()
}

/// Turn up to `n` of the build's Reflectors into Splitters of `rarity`, one at a time, each with the pair of output faces that most raises
/// the weapons' damage per second as the real simulator scores it (two half-size shots out-damage one big one: heavier shots fire slower
/// and damage is softened); a swap that does not help is not made, so the result is never weaker. Deterministic.
pub fn with_splitters(build: &Build, n: usize, rarity: u8) -> Build {
    let mut best = build.clone();
    let mut score = weapon_dps(&best);
    for _ in 0..n {
        let mut pick: Option<(f64, Build)> = None;
        // only a Reflector the energy really runs through can split it
        let flow = crate::flow::simulate_build(&best);
        for (pi, part) in best.parts.iter().enumerate() {
            let fed = |q: i32, r: i32| {
                flow.parts.iter().find(|f| f.slot == Some(part.slot)).and_then(|f| f.cells.iter().find(|c| c.coord == (q, r))).is_some_and(|c| c.energy > 0.0)
            };
            for (ti, t) in part.tiles.iter().enumerate() {
                if t.tile_type != "Reflector" || t.is_fixed || !fed(t.coord.q, t.coord.r) {
                    continue;
                }
                for a in 0..6u8 {
                    for b in (a + 1)..6u8 {
                        let mut cand = best.clone();
                        let tile = &mut cand.parts[pi].tiles[ti];
                        let coord = tile.coord;
                        *tile = crate::model::Tile::fresh("Splitter", rarity);
                        tile.coord = coord;
                        tile.faces = vec![a, b];
                        let s = weapon_dps(&cand);
                        if s > score * 1.03 && pick.as_ref().map_or(true, |(ps, _)| s > *ps) {
                            pick = Some((s, cand));
                        }
                    }
                }
            }
        }
        match pick {
            Some((s, b)) => {
                score = s;
                best = b;
            }
            None => break,
        }
    }
    best
}

/// The order a wave's upgraded components are handed out in: the torso first, then the head and the arms, then the legs and the backpack.
pub const UPGRADE_ORDER: [BodySlot; 7] =
    [BodySlot::Torso, BodySlot::Head, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Backpack];

/// How many of a wave's components (spread over its `bots` enemies) are upgraded (the user, 2026-11-25): none in wave 1, one in wave 2, rising evenly to a full
/// set of seven by wave 10 (between the bots of that wave), then more of every bot's components each wave until all of them are upgraded at wave 30.
pub fn upgraded_slot_total(wave: u32, bots: usize) -> usize {
    let full = UPGRADE_ORDER.len();
    let total = match wave {
        0..=1 => 0,
        2..=10 => (((wave - 1) as f32) * full as f32 / 9.0).round() as usize,
        _ => full.max((bots as f32 * full as f32 * ((wave - 10) as f32 / 20.0).min(1.0)).round() as usize),
    };
    total.min(bots.max(1) * full)
}

/// How many rarity steps above Common an upgraded component is in a wave: Rare (2) from wave 2, Legendary from wave 10, Mythic from wave 18.
pub fn upgrade_grade(wave: u32) -> u8 {
    (2 + wave.saturating_sub(2) / 8).min(4) as u8
}

/// Which components of which enemy are upgraded in `wave` (one list of slots per enemy, in spawn order). Every component is handed out once before any is
/// handed out twice, so a wave with two bots has its full set between them.
pub fn wave_upgrades(wave: u32, bots: usize) -> Vec<Vec<BodySlot>> {
    let mut out = vec![Vec::new(); bots];
    if bots == 0 {
        return out;
    }
    for k in 0..upgraded_slot_total(wave, bots) {
        let slot = UPGRADE_ORDER[k % UPGRADE_ORDER.len()];
        let bot = (k % UPGRADE_ORDER.len() + k / UPGRADE_ORDER.len()) % bots;
        if !out[bot].contains(&slot) {
            out[bot].push(slot);
        }
    }
    out
}

/// `base` with every component and every tile at Common: the plain bot an early wave starts from (the authored designs are Uncommon throughout).
pub fn to_common(base: &Build) -> Build {
    let mut b = base.clone();
    for p in b.parts.iter_mut() {
        p.rarity = 0;
        for t in p.tiles.iter_mut() {
            t.rarity = 0;
        }
    }
    b
}

/// `base` with the components in `slots` raised `grade` rarities (each component and every tile on it, to Mythic at most).
pub fn graded(base: &Build, slots: &[BodySlot], grade: u8) -> Build {
    let mut b = base.clone();
    for p in b.parts.iter_mut().filter(|p| slots.contains(&p.slot)) {
        p.rarity = (p.rarity + grade).min(4);
        for t in p.tiles.iter_mut() {
            t.rarity = (t.rarity + grade).min(4);
        }
    }
    b
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn later_enemies_carry_more_and_finer_splitters_and_never_get_weaker_for_them() {
        assert_eq!(splitters_for_band(1), (0, 0));
        assert!(splitters_for_band(4).0 > splitters_for_band(2).0);
        assert!(splitters_for_band(30).1 > splitters_for_band(2).1);
        let mut any = 0;
        for name in crate::enemydesign::role_names() {
            let Some(base) = crate::enemydesign::design_for(name, 1) else { continue };
            let routed = rebuild(&base, None, &stock_for_band(8), None).build;
            let split = with_splitters(&routed, 4, 2);
            assert!(weapon_dps(&split) >= weapon_dps(&routed) - 1e-6, "{name}: never weaker");
            any += split.parts.iter().flat_map(|p| p.tiles.iter()).filter(|t| t.tile_type == "Splitter").count();
        }
        assert!(any > 0, "some designs find a use for Splitters");
    }
    use crate::{flow, shots, Chassis};

    fn roster() -> Vec<(String, Build)> {
        ["assassin", "gunner", "pyro", "ranger", "warden"]
            .iter()
            .filter_map(|n| crate::load_build(&format!("{}/../../config/enemies/{n}.json", env!("CARGO_MANIFEST_DIR"))).ok().map(|b| (n.to_string(), b)))
            .collect()
    }

    fn volley(b: &Build) -> f32 {
        shots::mount_specs(b, &Chassis::standard(), &flow::simulate_build(b)).iter().map(|m| m.damage).sum()
    }

    #[test]
    fn bands_and_stock_grow_and_early_waves_are_untouched() {
        assert_eq!(band_of(1), 0);
        assert_eq!(band_of(9), 0);
        assert_eq!(band_of(10), 1);
        assert_eq!(band_of(14), 1);
        assert_eq!(band_of(15), 2);
        assert!(stock_for_band(0).is_empty());
        let count = |b: u32| stock_for_band(b).iter().map(|s| s.count).sum::<u32>();
        assert!(count(1) < count(5) && count(5) < count(20));
        assert!(stock_for_band(40).iter().all(|s| s.count <= 30), "ceilings hold");
        for (_, b) in roster() {
            assert_eq!(enemy_for_wave(&b, 5), b, "wave 5 is the design as authored");
        }
    }

    #[test]
    fn late_enemies_are_the_same_design_with_stronger_better_routed_weapons_and_it_is_deterministic() {
        let r = roster();
        if r.is_empty() {
            return; // G's demo builds are not on this machine
        }
        for (name, b) in &r {
            let t = std::time::Instant::now();
            let late = enemy_for_wave(b, 60);
            let ms = t.elapsed().as_millis();
            println!("{name}: volley {:.0} -> {:.0} at wave 60 ({ms} ms)", volley(b), volley(&late));
            assert!(volley(&late) >= volley(b) * 0.999, "{name} is never weaker");
            assert_eq!(late.parts.len(), b.parts.len());
            assert!(late.parts.iter().zip(&b.parts).all(|(l, o)| l.hexes == o.hexes && l.slot == o.slot), "same body");
            assert_eq!(late, enemy_for_wave(b, 60), "deterministic");
            assert!(ms < 20_000, "{name} took {ms} ms");
        }
    }

    #[test]
    fn enemy_upgrades_start_at_none_reach_a_full_set_between_the_bots_at_wave_ten_and_all_by_thirty() {
        assert_eq!(upgraded_slot_total(1, 1), 0, "wave 1 is pure basic components");
        assert_eq!(upgraded_slot_total(2, 1), 1, "wave 2 has one upgraded component");
        let single: Vec<usize> = (1..=10).map(|w| upgraded_slot_total(w, 2)).collect();
        assert!(single.windows(2).all(|p| p[1] >= p[0]), "it only goes up: {single:?}");
        assert_eq!(single[9], 7, "a full set by wave 10");
        // the full set at wave 10 is spread over its two bots, each component once
        let up = wave_upgrades(10, 2);
        let mut all: Vec<BodySlot> = up.iter().flatten().copied().collect();
        all.sort_by_key(|s| *s as u8);
        let mut want = UPGRADE_ORDER.to_vec();
        want.sort_by_key(|s| *s as u8);
        assert_eq!(all, want, "every component of the set is upgraded on one of the two bots");
        assert!(up.iter().all(|u| !u.is_empty()), "and both bots have some");
        // later waves upgrade more of every bot until everything is
        let full = wave_upgrades(30, 10);
        assert!(full.iter().all(|u| u.len() == 7), "wave 30: every bot has a full set");
        assert!(wave_upgrades(15, 6).iter().flatten().count() < wave_upgrades(25, 6).iter().flatten().count());
        // never more upgraded components than a bot has
        for w in 1..=60 {
            for bots in 1..=12 {
                assert!(wave_upgrades(w, bots).iter().all(|u| u.len() <= 7), "wave {w}, {bots} bots");
            }
        }
        assert_eq!([2, 9, 10, 17, 18, 40].map(upgrade_grade), [2, 2, 3, 3, 4, 4]);
    }

    #[test]
    fn common_and_graded_builds_change_only_the_rarity_of_the_chosen_components() {
        let starter = crate::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/enemies/gunner.json")).unwrap();
        let common = to_common(&starter);
        assert!(common.parts.iter().all(|p| p.rarity == 0 && p.tiles.iter().all(|t| t.rarity == 0)));
        let up = graded(&common, &[BodySlot::Torso, BodySlot::Head], 2);
        for p in &up.parts {
            let want = if matches!(p.slot, BodySlot::Torso | BodySlot::Head) { 2 } else { 0 };
            assert!(p.rarity == want && p.tiles.iter().all(|t| t.rarity == want), "{:?}", p.slot);
        }
        assert_eq!(graded(&common, &[BodySlot::Torso], 9).part(BodySlot::Torso).unwrap().rarity, 4, "capped at Mythic");
        assert_eq!(up.tile_count(), common.tile_count(), "no tile gained or lost");
    }
}
