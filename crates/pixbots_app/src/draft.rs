//! The per-run draft (EXEC_PLAN P4.3): after each wave cleared, three tiles are offered and the player keeps one or none (keys, a click
//! or the pad), on the table or over the garage. The next wave waits for the answer. The offer comes from the run's seed and the wave, and is
//! saved with the run.

use pixbots_sim::loot::{boosted_rarity, is_structural, MYTHIC, RARITY_NAMES, TILE_TYPES};
use pixbots_sim::LootTile;

/// The three tiles on offer after `wave` in the run with `seed`: three different kinds, no plumbing, at the wave's rarity band with the
/// usual chance of a step up. A Tractor Beam is only ever Mythic (the user, 2026-11-28), so below that it is passed over.
pub fn offer(seed: u64, wave: u32) -> [LootTile; 3] {
    let mut h = seed ^ (wave as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ 0xD1B5_4A32_D192_ED03;
    let mut next = || {
        h ^= h >> 33;
        h = h.wrapping_mul(0xFF51_AFD7_ED55_8CCD);
        h ^= h >> 33;
        h = h.wrapping_mul(0xC4CE_B9FE_1A85_EC53);
        h ^= h >> 33;
        (h >> 11) as f32 / (1u64 << 53) as f32
    };
    let base = band(wave);
    let mut out: Vec<LootTile> = Vec::new();
    let pool: Vec<&str> = TILE_TYPES.iter().copied().filter(|t| !is_structural(t)).collect();
    let mut guard = 0;
    while out.len() < 3 && guard < 200 {
        guard += 1;
        let kind = pool[((next() * pool.len() as f32) as usize).min(pool.len() - 1)];
        if out.iter().any(|t| t.tile_type == kind) {
            continue;
        }
        let rarity = boosted_rarity(base, wave, next(), next());
        if kind == "Tractor Beam" && rarity < MYTHIC {
            continue;
        }
        out.push(LootTile::new(kind, rarity));
    }
    while out.len() < 3 {
        out.push(LootTile::new("Amplifier", base));
    }
    [out[0].clone(), out[1].clone(), out[2].clone()]
}

/// The rarity a draft starts from on `wave` (the Splitter bands: Uncommon from 20, Rare from 50, Legendary from 100, Mythic from 150).
fn band(wave: u32) -> u8 {
    match wave {
        0..=19 => 0,
        20..=49 => 1,
        50..=99 => 2,
        100..=149 => 3,
        _ => MYTHIC,
    }
}

/// What a tile does, in one short line for its card (the garage's inspector says the same at length, with the numbers of the bot it is on).
pub fn blurb(kind: &str) -> &'static str {
    match kind {
        "Accumulator" => "SAVES UP SHOTS SO THE GUN BESIDE IT CAN FIRE ONE BIG ONE",
        "Amplifier" => "MAKES THE ENERGY PASSING THROUGH IT STRONGER",
        "Anchor" => "HOLDS YOU AGAINST AN ENEMY VORTEX'S PULL",
        "Buffer Cell" => "HOLDS ENERGY ONE STEP, THEN PASSES IT STRAIGHT ON",
        "Capacitor" => "THE FIRST VOLLEY OF EACH WAVE HITS HARDER",
        "Catalyst" => "MAKES ENERGY OF ONE ELEMENT STRONGER",
        "Chopper" => "CUTS ENERGY INTO MORE, SMALLER SHOTS",
        "Cloak Generator" => "HIDES YOU UNTIL YOU FIRE OR ARE HIT",
        "Component Link" => "CARRIES ENERGY ON TO ANOTHER PART OF THE BOT",
        "Decoy Projector" => "LEAVES A HOLOGRAM BEHIND THAT ENEMIES SHOOT AT",
        "Directional Conduit" => "GATHERS ENERGY FROM EVERY SIDE AND SENDS IT ONE WAY",
        "Drone Bay" => "SENDS OUT A DRONE THAT FIGHTS FOR YOU",
        "Elemental Infuser" => "TURNS PART OF PASSING ENERGY INTO ITS ELEMENT AND ADDS MORE",
        "Filter" => "LETS ONLY ONE ELEMENT THROUGH",
        "Freeze Guard" => "GUARDS AGAINST BEING FROZEN",
        "Heal Beacon" => "MENDS YOUR BODY WHEN YOU PRESS THE HEAL KEY",
        "Jammer Module" => "SPOILS THE AIM OF ENEMIES NEAR YOU",
        "Jumpjet" => "FLY LONGER, REFILL FASTER",
        "Lance Mount" => "A BEAM THROUGH EVERYTHING, EVERY 10 SECONDS",
        "Magnet" => "PULLS LOOT IN FROM FURTHER AWAY",
        "Maneuvering Thruster" => "QUICKER TO START, STOP AND TURN",
        "Missile Rack" => "FIRES MISSILES WHEN ENERGY REACHES IT",
        "Orbiting Array" => "A DOME OF ORBS ROUND YOU STOPS SHOTS",
        "Overclock" => "PUSHES ENERGY HARDER THAN AN AMPLIFIER",
        "Passive Tap" => "PASSES ENERGY ON AND SENDS A COPY OUT A SECOND FACE",
        "Phase Shifter" => "WALK THROUGH THE TABLE'S PIECES. ONLY WORKS AT MYTHIC",
        "Point-Defence Turret" => "SHOOTS DOWN ENEMY SHOTS CLOSE TO YOU",
        "Ram Plate" => "RUN INTO AN ENEMY TO HURT IT. LAND ON ONE TO CRUSH IT",
        "Reactive Plating" => "ANSWERS A HIT FROM CLOSE BY. NEEDS NO ENERGY",
        "Reflector" => "BENDS ENERGY SO IT CAN TURN A CORNER",
        "Remediation Matrix" => "GUARDS AGAINST EVERY STATUS. NEEDS A LOT OF ENERGY",
        "Resonator" => "STREAMS THAT MEET IN IT SHARE THEIR EFFECTS",
        "Shield Generator" => "A SHIELD SOAKS UP HITS FIRST, AND REFILLS",
        "Shock Guard" => "GUARDS AGAINST SHOCKS",
        "Smoke Grenade" => "A CLOUD THAT HIDES YOU AND HALVES HITS",
        "Splitter" => "SPLITS ENERGY SO MORE THAN ONE GUN CAN SHARE IT",
        "Spotter Uplink" => "YOUR MISSILES GO FOR A VEHICLE'S WEAK SPOTS",
        "Status Resist" => "GUARDS AGAINST A STATUS EFFECT",
        "Structural Strut" => "MAKES THE PART IT SITS IN TOUGHER",
        "Stun Guard" => "GUARDS AGAINST BEING STUNNED",
        "Tractor Beam" => "PULLS THE ENEMY YOU AIM AT TOWARD YOU",
        "Dichroic Filter" => "TURNS ONE STREAM, LETS THE OTHERS STRAIGHT THROUGH",
        "Weapon Mount" => "A GUN. IT FIRES WHEN ENERGY REACHES IT",
        _ => "",
    }
}

/// Seconds the cards must have been up before one can be taken: a key or trigger still going from the fight must not choose.
pub const FRESH_SECONDS: f32 = 0.5;

/// The tile draft between waves.
#[derive(Default)]
pub struct DraftState {
    /// The offers nobody has answered, oldest first: the wave each came from and its three tiles.
    pub offers: Vec<(u32, [LootTile; 3])>,
    /// The run's draft salt (the daily run shares one).
    pub salt: u64,
    pub taken: bool,
    /// Seconds the cards have been up.
    pub shown: f32,
}

impl DraftState {
    /// A wave was cleared: its own three tiles, behind any that still wait. (One offer a wave.)
    pub fn wave_cleared(&mut self, wave: u32) -> bool {
        if wave == 0 || self.offers.iter().any(|o| o.0 == wave) {
            return false;
        }
        self.offers.push((wave, offer(self.salt, wave)));
        true
    }

    /// Whether a choice counts yet.
    pub fn fresh(&self) -> bool {
        !self.offers.is_empty() && self.shown >= FRESH_SECONDS
    }

    /// Answer the offer in front: a card (0 to 2), or None to pass on all three. Gives the wave and the tile; None when nothing can be chosen yet.
    pub fn answer(&mut self, card: Option<usize>) -> Option<(u32, Option<LootTile>)> {
        if !self.fresh() {
            return None;
        }
        self.shown = 0.0; // the next offer, if one waits, needs a press of its own
        let (wave, tiles) = self.offers.remove(0);
        Some((wave, card.map(|k| tiles[k.min(2)].clone())))
    }
}

/// One card as the HUD draws it.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Card {
    pub key: String,
    pub rarity: u8,
    pub rarity_name: String,
    pub kind: String,
    pub text: String,
}

/// The three cards and, last, the row that passes on them, with the keys that take each.
pub fn cards(tiles: &[LootTile; 3], keys: [String; 4]) -> Vec<Card> {
    let [a, b, c, pass] = keys;
    let mut out: Vec<Card> = tiles
        .iter()
        .zip([a, b, c])
        .map(|(t, key)| Card {
            key,
            rarity: t.rarity,
            rarity_name: RARITY_NAMES[t.rarity.min(4) as usize].to_uppercase(),
            kind: t.tile_type.to_uppercase(),
            text: blurb(&t.tile_type).to_string(),
        })
        .collect();
    out.push(Card { key: pass, kind: "TAKE NONE OF THEM".into(), ..Default::default() });
    out
}

/// Where `n` cards are (x, y, w, h), on a screen of `w` by `h` in the HUD's space: up to three side by side, and the fourth is the row under them.
pub fn card_rects(w: f32, h: f32, n: usize) -> Vec<[f32; 4]> {
    let gap = 22.0f32;
    let cw = 250.0f32.min((w - 40.0 - gap * 2.0) / 3.0);
    let across = n.clamp(1, 3) as f32;
    // (the two cards before a tournament name up to three tiles: they are taller)
    let (ch, x0, y0) = (if n == 2 { 198.0 } else { 118.0 }, (w - (cw * across + gap * (across - 1.0))) * 0.5, h * 0.46);
    let place = |i: usize| if i < 3 { [x0 + i as f32 * (cw + gap), y0, cw, ch] } else { [(w - cw) * 0.5, y0 + ch + 12.0, cw, 30.0] };
    (0..n.min(4)).map(place).collect()
}

/// The card (0 to 2) or the row under them (3) at a point.
pub fn card_at(w: f32, h: f32, n: usize, p: [f32; 2]) -> Option<usize> {
    card_rects(w, h, n).iter().position(|r| p[0] >= r[0] && p[0] <= r[0] + r[2] && p[1] >= r[1] && p[1] <= r[1] + r[3])
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_offer_is_three_different_real_tiles_the_same_on_reload_and_better_later() {
        let a = offer(7, 3);
        assert_eq!(a, offer(7, 3), "the same seed and wave: the same offer");
        assert_ne!(a, offer(7, 4));
        assert!(a[0].tile_type != a[1].tile_type && a[1].tile_type != a[2].tile_type && a[0].tile_type != a[2].tile_type);
        for w in 1..200 {
            for t in offer(11, w) {
                assert!(!is_structural(&t.tile_type), "no plumbing");
                assert!(t.tile_type != "Tractor Beam" || t.rarity == MYTHIC, "a Tractor Beam is Mythic only");
                assert!(t.rarity >= band(w), "never below the wave's band");
            }
        }
        assert!(offer(3, 160).iter().all(|t| t.rarity == MYTHIC));
        assert_eq!(cards(&a, Default::default()).len(), 4, "three cards and the way past them");
    }

    #[test]
    fn a_key_still_held_from_the_fight_picks_nothing_and_every_cleared_wave_has_its_own_offer() {
        let mut d = DraftState { salt: 9, ..Default::default() };
        assert!(d.wave_cleared(4));
        assert!(!d.wave_cleared(4), "one offer a wave");
        assert_eq!(d.answer(Some(1)), None, "the cards have only just come up");
        d.shown = FRESH_SECONDS;
        assert!(d.wave_cleared(5), "an offer that waits does not cost the next wave its own");
        let (wave, tile) = d.answer(Some(1)).unwrap();
        assert_eq!((wave, tile), (4, Some(offer(9, 4)[1].clone())));
        assert_eq!(d.answer(Some(1)), None, "the same press does not answer the second offer too");
        d.shown = FRESH_SECONDS;
        assert_eq!(d.answer(None), Some((5, None)), "passing on all three is an answer");
        assert!(d.offers.is_empty() && !d.fresh());
    }

    #[test]
    fn every_tile_that_can_be_offered_says_what_it_does_on_its_card() {
        for t in TILE_TYPES.iter().filter(|t| !is_structural(t)) {
            let b = blurb(t);
            assert!(!b.is_empty() && b.len() <= 64, "{t}: {b:?}");
        }
    }

    #[test]
    fn a_click_finds_the_card_under_it_at_every_window_size() {
        for (w, h, n) in [(1280.0, 720.0, 4), (1920.0, 1080.0, 4), (800.0, 600.0, 4), (1280.0, 720.0, 2), (1280.0, 720.0, 3)] {
            assert_eq!(card_rects(w, h, n).len(), n);
            for (i, r) in card_rects(w, h, n).iter().enumerate() {
                assert!(r[0] >= 0.0 && r[0] + r[2] <= w && r[1] + r[3] <= h, "{w}x{h}: {r:?}");
                assert_eq!(card_at(w, h, n, [r[0] + r[2] * 0.5, r[1] + r[3] * 0.5]), Some(i));
            }
            assert_eq!(card_at(w, h, n, [2.0, 2.0]), None);
        }
    }
}
