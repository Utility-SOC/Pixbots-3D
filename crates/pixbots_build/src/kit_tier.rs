//! Body kit tiers (P3.10, the user 2026-11-25: one kit per rarity per vendor, plus champion kits). A tier *adds detail to the kit below it* so a vendor stays
//! recognisable from Common to Mythic: tier 0 is the plain kit, 1 (Uncommon) adds accent rings on the limbs, 2 (Rare) shoulder plates and hip guards, 3 (Legendary)
//! glowing strips and cuffs, 4 (Mythic) a chest core and a halo over the head, and 5 is the **champion** kit: gold laurels, a gold halo and gold trim over all of it.
//! The tier is a rule over the vendor's own accent colour, not a file per kit; the numbers below are the only hand-tuned part.

use crate::kit::{cyl, ell, glow, mirror, KitCtx, Pieces, Rb, V3};
use crate::model::BodySlot;

/// The highest tier: the champion kit.
pub const CHAMPION: u8 = 5;

pub const TIER_NAMES: [&str; 6] = ["COMMON", "UNCOMMON", "RARE", "LEGENDARY", "MYTHIC", "CHAMPION"];

pub const GOLD: V3 = [0.95, 0.78, 0.22];

/// A vendor's accent colour (what its tiers add in): the colour the maker is known by.
pub fn accent(kit: &str) -> V3 {
    match kit {
        "aegis" => [0.95, 0.78, 0.22],
        "farsight" => [0.45, 0.72, 0.35],
        "velocity" => [1.0, 0.50, 0.12],
        "keeneye" => [0.80, 0.62, 0.25],
        "prime" => [1.0, 0.72, 0.05],
        "shadow" => [0.62, 0.36, 0.90],
        "gridwork" => [1.0, 0.65, 0.10],
        "heartwood" => [0.55, 0.85, 0.30],
        _ => GOLD,
    }
}

/// The extra pieces a tier adds on top of `kit`, by slot (everything below the tier too). Tier 0 adds nothing. `paint` is the player's trim colour, if painted
/// (the champion kit stays gold).
pub fn tier_pieces(kit: &str, tier: u8, c: &KitCtx, paint: Option<V3>) -> Pieces {
    let mut o = Pieces::default();
    let tier = tier.min(CHAMPION);
    if tier == 0 {
        return o;
    }
    let champion = tier == CHAMPION;
    let a = if champion { GOLD } else { paint.unwrap_or_else(|| accent(kit)) };
    let lit = glow(a);
    let t = c.torso;
    let (tc, th) = (t.c(), t.h());
    // Uncommon: accent rings on every limb (a second ring from Rare)
    mirror(|s| {
        for (arm, slot) in [(true, if s < 0.0 { BodySlot::LeftArm } else { BodySlot::RightArm }), (false, if s < 0.0 { BodySlot::LeftLeg } else { BodySlot::RightLeg })] {
            let b = if arm { c.arm(s) } else { c.leg(s) };
            let Some(b) = b else { continue };
            let (bc, bh) = (b.c(), b.h());
            let r = bh[0].max(bh[2]) + 0.55;
            let v = o.slot(slot);
            cyl(v, [bc[0], b.lo[1] + bh[1] * 0.35, bc[2]], [bc[0], b.lo[1] + bh[1] * 0.35 + 0.5, bc[2]], r + 0.2, 14, a);
            if tier >= 2 {
                cyl(v, [bc[0], b.lo[1] + bh[1] * 1.3, bc[2]], [bc[0], b.lo[1] + bh[1] * 1.3 + 0.5, bc[2]], r + 0.2, 14, a);
            }
            if tier >= 3 {
                // a glowing cuff at the wrist or ankle
                cyl(v, [bc[0], b.lo[1] + 0.15, bc[2]], [bc[0], b.lo[1] + 0.5, bc[2]], r + 0.15, 14, lit);
            }
        }
    });
    // Rare: shoulder plates and hip guards
    if tier >= 2 {
        let v = o.slot(BodySlot::Torso);
        mirror(|s| {
            Rb::new([tc[0] + s * (th[0] + 0.9), t.hi[1] + 0.1, tc[2]], [2.0, 0.7, th[2] * 1.0]).r(0.3).col(v, a);
            Rb::new([tc[0] + s * (th[0] * 0.75), t.lo[1] + 0.3, t.lo[2] - 0.35], [th[0] * 0.3, 0.5, 0.35]).r(0.2).col(v, a);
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
    // Champion: gold laurel fins on the back, a second, taller halo and gold on the shoulders and the chest
    if champion {
        let v = o.slot(BodySlot::Torso);
        mirror(|s| {
            Rb::new([tc[0] + s * (th[0] + 1.6), t.hi[1] + 1.2, tc[2] + 0.4], [0.35, 1.6, 0.9]).r(0.15).rot(0.0, 0.0, s * 0.45).col(v, GOLD);
            Rb::new([tc[0] + s * (th[0] + 2.4), t.hi[1] + 0.2, tc[2] + 0.4], [0.3, 1.2, 0.8]).r(0.15).rot(0.0, 0.0, s * 0.8).col(v, GOLD);
        });
        Rb::new([tc[0], tc[1] + th[1] * 0.55, t.lo[2] - 0.6], [th[0] * 0.5, 0.25, 0.3]).r(0.1).col(v, GOLD);
        if let Some(h) = c.head {
            let (hc, hh) = (h.c(), h.h());
            let y = h.hi[1] + 2.0;
            cyl(o.slot(BodySlot::Head), [hc[0], y, hc[2]], [hc[0], y + 0.12, hc[2]], hh[0].max(hh[2]) + 0.9, 24, glow(GOLD));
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
        KitCtx { torso: Bounds { lo: [-4.0, 8.0, -3.0], hi: [4.0, 16.0, 3.0] }, head: b([-2.0, 16.0, -2.0], [2.0, 20.0, 2.0]), larm: b([-8.0, 8.0, -1.5], [-5.0, 16.0, 1.5]), rarm: b([5.0, 8.0, -1.5], [8.0, 16.0, 1.5]), lleg: b([-3.5, 0.0, -1.5], [-0.5, 8.0, 1.5]), rleg: b([0.5, 0.0, -1.5], [3.5, 8.0, 1.5]), pack: b([-3.0, 9.0, 3.0], [3.0, 15.0, 5.0]), ankle: 2.0, knee: 4.0, hip: 7.0 }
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
    fn tiers_are_in_the_vendors_own_colour_and_the_champion_is_gold() {
        let cx = ctx();
        let colours = |k: &str, t: u8| -> Vec<[u32; 3]> {
            let p = tier_pieces(k, t, &cx, None);
            [BodySlot::Torso, BodySlot::LeftArm].iter().flat_map(|s| p.of(*s).iter().map(|v| [(v.color[0] * 100.0) as u32, (v.color[1] * 100.0) as u32, (v.color[2] * 100.0) as u32])).collect()
        };
        assert_ne!(accent("shadow"), accent("heartwood"));
        let g = [(GOLD[0] * 100.0) as u32, (GOLD[1] * 100.0) as u32, (GOLD[2] * 100.0) as u32];
        assert!(colours("shadow", 2).iter().all(|c| *c != g), "a Shadow Rare kit has no gold");
        assert!(colours("shadow", CHAMPION).contains(&g), "the champion kit is gold whatever the vendor");
    }
}
