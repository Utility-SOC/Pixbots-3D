//! Body kit tiers (P3.10, the user 2026-11-25: one kit per rarity per vendor, plus champion kits). A tier *adds detail to the kit below it* so a vendor stays
//! recognisable from Common to Mythic: tier 0 is the plain kit, 1 (Uncommon) adds accent rings on the limbs, 2 (Rare) shoulder plates and hip guards, 3 (Legendary)
//! glowing strips and cuffs, 4 (Mythic) a chest core and a halo over the head. The sixth level is **Tournament** (the owner, 2026-12-31: "the prize kits should
//! just be better versions of the sponsoring maker's kit"): everything below it in the maker's own colour, with lit edges on the shoulders and hips and a lit band
//! round every limb. Tiers 5 to 10 are that level as each league gives it (the user, 2026-11-26): only the laurels, the second halo and the badge on the chest
//! are in the league's metal: Bronze (Common), Silver (Uncommon), Sapphire (Rare), Gold (Legendary), Prismatic (Mythic: a different hue on each) and Grand
//! (platinum, with a crown). They are tournament prizes only, and looks only, like every kit.
//! The tier is a rule over the vendor's own accent colour, not a file per kit; the numbers below are the only hand-tuned part.

use crate::kit::{cyl, ell, glow, mirror, KitCtx, Pieces, Rb, V3};
use crate::model::BodySlot;
use pixbots_dmath::Det as _;

/// The first champion kit's tier (the Common league's Bronze); `CHAMPION + league` is each league's.
pub const CHAMPION: u8 = 5;
/// The champion kits: one per league, Common to Mythic, then the Grand Championship.
pub const LEAGUES: u8 = 6;
/// The highest tier: the Grand Championship's kit.
pub const MAX_TIER: u8 = CHAMPION + LEAGUES - 1;
/// The Mythic league's kit is prismatic.
const PRISMATIC: u8 = 4;
/// The Grand Championship's kit wears a crown.
pub const GRAND: u8 = 5;

/// The champion kit tier for a league (0 Common to 4 Mythic, 5 the Grand Championship).
pub fn champion_tier(league: u8) -> u8 {
    CHAMPION + league.min(LEAGUES - 1)
}

/// Which league's champion kit a tier is, if it is one.
pub fn league_of(tier: u8) -> Option<u8> {
    (tier >= CHAMPION).then(|| tier.min(MAX_TIER) - CHAMPION)
}

/// The tier names, Common to Mythic, then each league's champion kit (`config/tables/kit_tiers.json`).
pub fn tier_name(tier: u8) -> &'static str {
    let t = crate::tables::kit_tiers();
    match league_of(tier) {
        Some(l) => t.champions.get(l as usize).map_or("CHAMPION", |c| c.0.as_str()),
        None => t.tier_names.get(tier as usize).map_or("", |s| s.as_str()),
    }
}

/// A champion kit's metal, piece by piece: one metal per league, except the Mythic kit, whose every piece is a different hue.
pub fn metal(league: u8, piece: usize) -> V3 {
    const PRISM: [V3; 6] = [[1.0, 0.36, 0.40], [1.0, 0.68, 0.22], [0.96, 0.94, 0.34], [0.34, 0.94, 0.52], [0.32, 0.62, 1.0], [0.78, 0.42, 1.0]];
    if league == PRISMATIC {
        return PRISM[piece % PRISM.len()];
    }
    crate::tables::kit_tiers().champions.get(league as usize).map_or_else(gold, |c| c.1)
}

/// The champion kit's gold.
pub fn gold() -> V3 {
    crate::tables::kit_tiers().champion_gold
}

/// A vendor's accent colour (what its tiers add in): the colour the maker is known by, from the kit tier table (gold for an unknown kit).
pub fn accent(kit: &str) -> V3 {
    crate::tables::kit_tiers().makers.iter().find(|m| m.0 == kit).map_or_else(gold, |m| m.1)
}

/// The extra pieces a tier adds on top of `kit`, by slot (everything below the tier too). Tier 0 adds nothing. `paint` is the player's trim colour, if painted
/// (a tournament kit's laurels keep the league's metal).
pub fn tier_pieces(kit: &str, tier: u8, c: &KitCtx, paint: Option<V3>) -> Pieces {
    let mut o = Pieces::default();
    let tier = tier.min(MAX_TIER);
    if tier == 0 {
        return o;
    }
    let league = league_of(tier);
    let own = paint.unwrap_or_else(|| accent(kit));
    let lit = glow(own);
    let t = c.torso;
    let (tc, th) = (t.c(), t.h());
    // Uncommon: accent rings on every limb (a second ring from Rare)
    mirror(|s| {
        for (arm, slot) in
            [(true, if s < 0.0 { BodySlot::LeftArm } else { BodySlot::RightArm }), (false, if s < 0.0 { BodySlot::LeftLeg } else { BodySlot::RightLeg })]
        {
            let b = if arm { c.arm(s) } else { c.leg(s) };
            let Some(b) = b else { continue };
            let (bc, bh) = (b.c(), b.h());
            let r = bh[0].max(bh[2]) + 0.55;
            let v = o.slot(slot);
            cyl(v, [bc[0], b.lo[1] + bh[1] * 0.35, bc[2]], [bc[0], b.lo[1] + bh[1] * 0.35 + 0.5, bc[2]], r + 0.2, 14, own);
            if tier >= 2 {
                cyl(v, [bc[0], b.lo[1] + bh[1] * 1.3, bc[2]], [bc[0], b.lo[1] + bh[1] * 1.3 + 0.5, bc[2]], r + 0.2, 14, own);
            }
            if tier >= 3 {
                // a glowing cuff at the wrist or ankle
                cyl(v, [bc[0], b.lo[1] + 0.15, bc[2]], [bc[0], b.lo[1] + 0.5, bc[2]], r + 0.15, 14, lit);
            }
            if league.is_some() {
                // Tournament: a lit band between the two rings
                let y = b.lo[1] + bh[1] * 0.85;
                cyl(v, [bc[0], y, bc[2]], [bc[0], y + 0.18, bc[2]], r + 0.1, 14, lit);
            }
        }
    });
    // Rare: shoulder plates and hip guards
    if tier >= 2 {
        let v = o.slot(BodySlot::Torso);
        mirror(|s| {
            Rb::new([tc[0] + s * (th[0] + 0.9), t.hi[1] + 0.1, tc[2]], [2.0, 0.7, th[2] * 1.0]).r(0.3).col(v, own);
            Rb::new([tc[0] + s * (th[0] * 0.75), t.lo[1] + 0.3, t.lo[2] - 0.35], [th[0] * 0.3, 0.5, 0.35]).r(0.2).col(v, own);
            if league.is_some() {
                // Tournament: a lit edge along each of them
                Rb::new([tc[0] + s * (th[0] + 2.75), t.hi[1] + 0.25, tc[2]], [0.18, 0.3, th[2] * 0.9]).r(0.08).col(v, lit);
                Rb::new([tc[0] + s * (th[0] * 0.75), t.lo[1] + 0.3, t.lo[2] - 0.75], [th[0] * 0.26, 0.14, 0.12]).r(0.05).col(v, lit);
            }
        });
    }
    // Legendary: glowing strips down the chest
    if tier >= 3 {
        let v = o.slot(BodySlot::Torso);
        mirror(|s| {
            Rb::new([tc[0] + s * th[0] * 0.4, tc[1], t.lo[2] - 0.5], [0.3, th[1] * 0.8, 0.2]).r(0.08).col(v, lit);
        });
    }
    // Mythic: a chest core and a halo over the head
    if tier >= 4 {
        ell(o.slot(BodySlot::Torso), [tc[0], tc[1] + th[1] * 0.2, t.lo[2] - 0.7], [1.4, 1.4, 0.8], [0.0; 3], true, lit);
        if let Some(h) = c.head {
            let (hc, hh) = (h.c(), h.h());
            let y = h.hi[1] + 1.1;
            cyl(o.slot(BodySlot::Head), [hc[0], y, hc[2]], [hc[0], y + 0.18, hc[2]], hh[0].max(hh[2]) + 1.6, 24, lit);
        }
    }
    // Tournament: laurel fins on the back, a second, taller halo and a badge on the chest, in the league's metal
    if let Some(l) = league {
        let v = o.slot(BodySlot::Torso);
        mirror(|s| {
            let i = (s > 0.0) as usize;
            Rb::new([tc[0] + s * (th[0] + 1.6), t.hi[1] + 1.2, tc[2] + 0.4], [0.35, 1.6, 0.9]).r(0.15).rot(0.0, 0.0, s * 0.45).col(v, metal(l, i));
            Rb::new([tc[0] + s * (th[0] + 2.4), t.hi[1] + 0.2, tc[2] + 0.4], [0.3, 1.2, 0.8]).r(0.15).rot(0.0, 0.0, s * 0.8).col(v, metal(l, i + 2));
        });
        Rb::new([tc[0], tc[1] + th[1] * 0.55, t.lo[2] - 0.6], [th[0] * 0.5, 0.25, 0.3]).r(0.1).col(v, metal(l, 4));
        if let Some(h) = c.head {
            let (hc, hh) = (h.c(), h.h());
            let y = h.hi[1] + 2.0;
            let hv = o.slot(BodySlot::Head);
            cyl(hv, [hc[0], y, hc[2]], [hc[0], y + 0.12, hc[2]], hh[0].max(hh[2]) + 0.9, 24, glow(metal(l, 5)));
            // the Grand Championship's crown: a band with five points and a glowing stone at the front
            if l == GRAND {
                let top = h.hi[1];
                let rad = hh[0].min(hh[2]) * 0.8;
                cyl(hv, [hc[0], top, hc[2]], [hc[0], top + 0.6, hc[2]], rad, 20, metal(l, 0));
                for k in 0..5 {
                    let ang = k as f32 / 5.0 * std::f32::consts::TAU;
                    let (px, pz) = (hc[0] + ang.dsin() * rad * 0.92, hc[2] + ang.dcos() * rad * 0.92);
                    Rb::new([px, top + 1.0, pz], [0.28, 0.55, 0.28]).r(0.1).rot(0.0, ang, 0.0).col(hv, metal(l, 0));
                }
                ell(hv, [hc[0], top + 0.3, hc[2] - rad - 0.05], [0.35, 0.35, 0.2], [0.0; 3], true, glow([0.95, 0.2, 0.3]));
            }
        }
    }
    o
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::kit::{Bounds, KitCtx};

    fn ctx() -> KitCtx {
        let b = |lo: V3, hi: V3| Some(Bounds { lo, hi });
        KitCtx {
            torso: Bounds { lo: [-4.0, 8.0, -3.0], hi: [4.0, 16.0, 3.0] },
            head: b([-2.0, 16.0, -2.0], [2.0, 20.0, 2.0]),
            larm: b([-8.0, 8.0, -1.5], [-5.0, 16.0, 1.5]),
            rarm: b([5.0, 8.0, -1.5], [8.0, 16.0, 1.5]),
            lleg: b([-3.5, 0.0, -1.5], [-0.5, 8.0, 1.5]),
            rleg: b([0.5, 0.0, -1.5], [3.5, 8.0, 1.5]),
            pack: b([-3.0, 9.0, 3.0], [3.0, 15.0, 5.0]),
            ankle: 2.0,
            knee: 4.0,
            hip: 7.0,
        }
    }

    #[test]
    fn each_tier_adds_detail_to_the_one_below_for_every_vendor() {
        for k in crate::kit::kits() {
            let counts: Vec<usize> = (0..=CHAMPION).map(|t| tier_pieces(k.id, t, &ctx(), None).total()).collect();
            assert_eq!(counts[0], 0, "{}: tier 0 is the plain kit", k.id);
            assert!(counts.windows(2).all(|w| w[1] > w[0]), "{}: every tier adds pieces: {counts:?}", k.id);
        }
    }

    #[test]
    fn there_are_six_champion_kits_each_in_its_own_metal_and_the_grand_one_is_crowned() {
        let cx = ctx();
        let colours = |t: u8| -> std::collections::BTreeSet<[u32; 3]> {
            let p = tier_pieces("aegis", t, &cx, None);
            p.of(BodySlot::Torso).iter().map(|v| [(v.color[0] * 100.0) as u32, (v.color[1] * 100.0) as u32, (v.color[2] * 100.0) as u32]).collect()
        };
        let sets: Vec<_> = (0..LEAGUES).map(|l| colours(champion_tier(l))).collect();
        for a in 0..sets.len() {
            for b in a + 1..sets.len() {
                assert_ne!(sets[a], sets[b], "league {a} and {b} champion kits look the same");
            }
        }
        assert!(sets[PRISMATIC as usize].len() > sets[0].len(), "the prismatic kit has more hues than the bronze one");
        let pieces = |t: u8| tier_pieces("aegis", t, &cx, None).total();
        assert!(pieces(champion_tier(GRAND)) > pieces(champion_tier(0)), "the Grand Championship's kit adds a crown");
        assert_eq!((league_of(4), league_of(CHAMPION), league_of(MAX_TIER), league_of(200)), (None, Some(0), Some(5), Some(5)));
        assert_eq!(tier_name(champion_tier(2)), "SAPPHIRE CHAMPION");
        assert_eq!(tier_name(3), "LEGENDARY");
    }

    #[test]
    fn a_tournament_kit_is_the_makers_own_look_one_level_above_mythic() {
        let cx = ctx();
        let key = |c: [f32; 3]| [(c[0] * 100.0) as u32, (c[1] * 100.0) as u32, (c[2] * 100.0) as u32];
        for k in crate::kit::kits() {
            let own = key(accent(k.id));
            for l in 0..LEAGUES {
                let p = tier_pieces(k.id, champion_tier(l), &cx, None);
                assert!(p.total() > tier_pieces(k.id, 4, &cx, None).total(), "{}: richer than Mythic", k.id);
                for slot in [BodySlot::LeftArm, BodySlot::RightLeg] {
                    // (a lit piece has the same hue, brighter: the plain rings are the ones to compare)
                    assert!(
                        p.of(slot).iter().any(|v| key([v.color[0], v.color[1], v.color[2]]) == own),
                        "{} league {l}: the limbs are the maker's colour",
                        k.id
                    );
                    let metal = key(metal(l, 0));
                    assert!(
                        metal == own || p.of(slot).iter().all(|v| key([v.color[0], v.color[1], v.color[2]]) != metal),
                        "{} league {l}: no league metal on the limbs",
                        k.id
                    );
                }
            }
        }
    }

    #[test]
    fn tiers_are_in_the_vendors_own_colour_and_the_champion_is_gold() {
        let cx = ctx();
        let colours = |k: &str, t: u8| -> Vec<[u32; 3]> {
            let p = tier_pieces(k, t, &cx, None);
            [BodySlot::Torso, BodySlot::LeftArm]
                .iter()
                .flat_map(|s| p.of(*s).iter().map(|v| [(v.color[0] * 100.0) as u32, (v.color[1] * 100.0) as u32, (v.color[2] * 100.0) as u32]))
                .collect()
        };
        assert_ne!(accent("shadow"), accent("heartwood"));
        let g = [(gold()[0] * 100.0) as u32, (gold()[1] * 100.0) as u32, (gold()[2] * 100.0) as u32];
        assert!(colours("shadow", 2).iter().all(|c| *c != g), "a Shadow Rare kit has no gold");
        assert!(colours("shadow", champion_tier(3)).contains(&g), "the Legendary league's laurels are gold whatever the vendor");
    }
}
