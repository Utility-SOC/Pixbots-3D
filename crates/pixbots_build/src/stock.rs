//! The shop's stock: how full each maker's bay of shelves is (see docs/SHOP_SHELVES.md).
//!
//! A level runs from 0 (bare) to 1 (full). Between rep visits it wanders semi-randomly and smoothly over the waves; a rep visit fills that maker's bay
//! to 1.0 and the level then eases back to its wander over `VISIT_DECAY_WAVES`. Everything is a pure function of the run seed, the maker, the wave and the
//! recorded visits, so a replay or a save agrees with itself. The shelves draw a slot filled when its own fixed random number is below the level, so the
//! same boxes always sit in the same places and a rising level only adds boxes.

/// How many makers have a bay (the seven brands of Pixbots-G plus Heartwood Biologics, in wall-ad order: Farsight, Aegis, Shadow, Velocity, Keeneye, Prime, Gridwork, Heartwood).
pub const MAKERS: usize = 8;
/// The wander never goes below or above these between visits.
pub const MIN_LEVEL: f32 = 0.15;
pub const MAX_LEVEL: f32 = 0.90;
/// Waves between two knots of the wander (it is smooth between them).
pub const WANDER_WAVES: u32 = 6;
/// A fully stocked bay after a visit holds for `VISIT_HOLD_WAVES`, then eases back to its wander over `VISIT_DECAY_WAVES`.
pub const VISIT_HOLD_WAVES: u32 = 2;
pub const VISIT_DECAY_WAVES: u32 = 12;
/// Under this a rep treats the shelf as bare (sold out); under `LOW_LEVEL` as barely stocked.
pub const SOLD_OUT_LEVEL: f32 = 0.05;
pub const LOW_LEVEL: f32 = 0.25;
/// At or over this the bay counts as full.
pub const FULL_LEVEL: f32 = 0.85;

/// How a rep finds a bay.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum StockState {
    Full,
    Fine,
    /// Barely stocked: "Where's Aegis?"
    Low,
    /// Bare: "you didn't buy enough".
    SoldOut,
}

/// Which scene a rep visit plays (the files in `config/cutscenes/`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RepScene {
    Friendly,
    NotStocked,
    SoldOut,
}

impl RepScene {
    /// The cutscene file for the cold scenes (the friendly visit is the sticky note of the beat).
    pub fn file(self) -> Option<&'static str> {
        match self {
            RepScene::Friendly => None,
            RepScene::NotStocked => Some("config/cutscenes/rep_menace_not_stocked.json"),
            RepScene::SoldOut => Some("config/cutscenes/rep_menace_sold_out.json"),
        }
    }
}

/// The maker whose rep arrives with a story beat of the `rep` channel (the beat table does not name one).
pub fn rep_for_beat(wave: u32) -> Option<usize> {
    match wave {
        90 => Some(1),  // Aegis
        120 => Some(5), // Prime
        _ => None,
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct Stock {
    pub seed: u32,
    /// The wave of each maker's last rep visit.
    pub visits: [Option<u32>; MAKERS],
    /// A level forced by the story or a debug flag (wins over everything).
    pub forced: [Option<f32>; MAKERS],
}

/// A small integer hash to a number in [0, 1).
fn unit(a: u32, b: u32, c: u32) -> f32 {
    let mut h = a.wrapping_mul(0x9E37_79B1) ^ b.wrapping_mul(0x85EB_CA6B) ^ c.wrapping_mul(0xC2B2_AE35);
    h ^= h >> 15;
    h = h.wrapping_mul(0x2C1B_3C6D);
    h ^= h >> 12;
    h = h.wrapping_mul(0x297A_2D39);
    h ^= h >> 15;
    (h >> 8) as f32 / (1u32 << 24) as f32
}

impl Stock {
    pub fn new(seed: u32) -> Self {
        Self { seed, visits: [None; MAKERS], forced: [None; MAKERS] }
    }

    /// The semi-random level a maker's bay drifts to when no rep has been (smooth value noise over the waves).
    pub fn wander(&self, maker: usize, wave: u32) -> f32 {
        let (k, f) = (wave / WANDER_WAVES, (wave % WANDER_WAVES) as f32 / WANDER_WAVES as f32);
        let knot = |k: u32| MIN_LEVEL + unit(self.seed, maker as u32 + 1, k) * (MAX_LEVEL - MIN_LEVEL);
        let t = f * f * (3.0 - 2.0 * f);
        knot(k) + (knot(k + 1) - knot(k)) * t
    }

    /// How full the bay is at `wave`, 0 to 1.
    pub fn level(&self, maker: usize, wave: u32) -> f32 {
        let maker = maker.min(MAKERS - 1);
        if let Some(f) = self.forced[maker] {
            return f.clamp(0.0, 1.0);
        }
        let base = self.wander(maker, wave);
        match self.visits[maker] {
            Some(v) if wave >= v => {
                let since = wave - v;
                if since <= VISIT_HOLD_WAVES {
                    1.0
                } else {
                    let t = ((since - VISIT_HOLD_WAVES) as f32 / VISIT_DECAY_WAVES as f32).clamp(0.0, 1.0);
                    let t = t * t * (3.0 - 2.0 * t);
                    1.0 + (base - 1.0) * t
                }
            }
            _ => base,
        }
    }

    /// Every bay's level at `wave`.
    pub fn levels(&self, wave: u32) -> [f32; MAKERS] {
        let mut out = [0.0; MAKERS];
        for (m, o) in out.iter_mut().enumerate() {
            *o = self.level(m, wave);
        }
        out
    }

    /// A rep from `maker` came at `wave`: the bay is filled to the brim (and any forced level is lifted).
    pub fn visit(&mut self, maker: usize, wave: u32) {
        let maker = maker.min(MAKERS - 1);
        self.visits[maker] = Some(wave);
        self.forced[maker] = None;
    }

    pub fn state(&self, maker: usize, wave: u32) -> StockState {
        Self::state_of(self.level(maker, wave))
    }

    pub fn state_of(level: f32) -> StockState {
        if level < SOLD_OUT_LEVEL {
            StockState::SoldOut
        } else if level < LOW_LEVEL {
            StockState::Low
        } else if level >= FULL_LEVEL {
            StockState::Full
        } else {
            StockState::Fine
        }
    }

    /// The scene a rep from `maker` plays if he arrives at `wave`: friendly when the shelf is healthy, cold when it is bare or nearly.
    pub fn rep_scene(&self, maker: usize, wave: u32) -> RepScene {
        match self.state(maker, wave) {
            StockState::SoldOut => RepScene::SoldOut,
            StockState::Low => RepScene::NotStocked,
            _ => RepScene::Friendly,
        }
    }

    /// A story beat of the rep channel at `beat_wave` arrives: which maker's rep it is and which scene he plays given how full his bay is, and the visit
    /// fills the bay. None for a beat that is not a rep's.
    pub fn deliver_rep(&mut self, beat_wave: u32) -> Option<(usize, RepScene)> {
        let maker = rep_for_beat(beat_wave)?;
        let scene = self.rep_scene(maker, beat_wave);
        self.visit(maker, beat_wave);
        Some((maker, scene))
    }

    /// Parse `farsight=0.2,aegis=1,3=0` into forced levels (names are matched by their first letters, or use the number 0 to 6).
    pub fn force_from(&mut self, spec: &str) -> Result<(), String> {
        const NAMES: [&str; MAKERS] = ["farsight", "aegis", "shadow", "velocity", "keeneye", "prime", "gridwork", "heartwood"];
        for part in spec.split(',').map(str::trim).filter(|p| !p.is_empty()) {
            let (k, v) = part.split_once('=').ok_or_else(|| format!("stock: '{part}' is not maker=level"))?;
            let k = k.trim().to_ascii_lowercase();
            let maker = k.parse::<usize>().ok().filter(|m| *m < MAKERS).or_else(|| NAMES.iter().position(|n| n.starts_with(&k) && !k.is_empty())).ok_or_else(|| format!("stock: unknown maker '{k}'"))?;
            let v: f32 = v.trim().parse().map_err(|_| format!("stock: '{v}' is not a number"))?;
            self.forced[maker] = Some(v.clamp(0.0, 1.0));
        }
        Ok(())
    }
}

/// The fixed random number of one place on one shelf of one maker's bay, in [0, 1) (`extra` gives a place more numbers, for sizes and colours).
pub fn slot_hash(maker: usize, shelf: usize, slot: usize, extra: u32) -> f32 {
    unit(0x5107 + extra, (maker * 16 + shelf) as u32 + 1, slot as u32 + 1)
}

/// A slot (a place on a shelf, with its own fixed random number `slot_hash` in [0, 1)) is filled when the level is above that number.
pub fn slot_filled(level: f32, slot_hash: f32) -> bool {
    slot_hash < level
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_wander_is_deterministic_bounded_smooth_and_different_for_each_maker_and_seed() {
        let s = Stock::new(7);
        let mut seen = std::collections::HashSet::new();
        for m in 0..MAKERS {
            let mut last = s.wander(m, 0);
            for w in 0..200 {
                let v = s.wander(m, w);
                assert!((MIN_LEVEL..=MAX_LEVEL).contains(&v), "{m} {w}: {v}");
                assert!((v - last).abs() < 0.3, "smooth: {last} -> {v}");
                assert_eq!(v, Stock::new(7).wander(m, w), "pure");
                last = v;
            }
            seen.insert((s.wander(m, 40) * 1000.0) as i32);
        }
        assert!(seen.len() >= 5, "the makers do not move in lockstep: {seen:?}");
        assert_ne!(Stock::new(7).wander(2, 40), Stock::new(8).wander(2, 40), "another seed, another shop");
        let wide = (0..MAKERS).any(|m| {
            let v: Vec<f32> = (0..300).map(|w| s.wander(m, w)).collect();
            v.iter().cloned().fold(f32::MIN, f32::max) - v.iter().cloned().fold(f32::MAX, f32::min) > 0.4
        });
        assert!(wide, "it really varies");
    }

    #[test]
    fn a_rep_visit_fills_the_bay_holds_it_full_and_then_eases_back_to_the_wander() {
        let mut s = Stock::new(3);
        let w0 = 90;
        let before = s.level(1, w0);
        s.visit(1, w0);
        assert_eq!(s.level(1, w0), 1.0);
        assert_eq!(s.level(1, w0 + VISIT_HOLD_WAVES), 1.0);
        let mut last = 1.0f32;
        for w in (w0 + VISIT_HOLD_WAVES)..(w0 + VISIT_HOLD_WAVES + VISIT_DECAY_WAVES + 5) {
            let l = s.level(1, w);
            assert!(l >= s.wander(1, w) - 1e-4, "never under the wander");
            if s.wander(1, w) < 0.9 && w < w0 + VISIT_HOLD_WAVES + VISIT_DECAY_WAVES {
                assert!(l <= last + 0.15, "eases back, no jumps: {last} -> {l}");
            }
            last = l;
        }
        let after = w0 + VISIT_HOLD_WAVES + VISIT_DECAY_WAVES;
        assert!((s.level(1, after) - s.wander(1, after)).abs() < 1e-4, "back on the wander");
        assert!((s.level(2, w0) - Stock::new(3).level(2, w0)).abs() < 1e-6, "the other makers are untouched");
        let _ = before;
        assert_eq!(s.level(1, w0 - 5), Stock::new(3).level(1, w0 - 5), "a visit does not rewrite the past");
    }

    #[test]
    fn a_forced_level_wins_until_a_visit_lifts_it_and_states_and_scenes_follow_the_level() {
        let mut s = Stock::new(1);
        s.force_from("aegis=0, 3=0.1, shadow=1").unwrap();
        assert_eq!(s.level(1, 50), 0.0);
        assert_eq!(s.state(1, 50), StockState::SoldOut);
        assert_eq!(s.rep_scene(1, 50), RepScene::SoldOut);
        assert_eq!(s.state(3, 50), StockState::Low);
        assert_eq!(s.rep_scene(3, 50), RepScene::NotStocked);
        assert_eq!(s.state(2, 50), StockState::Full);
        assert_eq!(s.rep_scene(2, 50), RepScene::Friendly);
        s.visit(1, 50);
        assert_eq!(s.level(1, 50), 1.0, "the visit fills the bare bay");
        assert_eq!(s.rep_scene(1, 50), RepScene::Friendly);
        assert!(s.force_from("nobody=1").is_err() && s.force_from("aegis").is_err() && s.force_from("aegis=x").is_err());
        assert!(RepScene::SoldOut.file().unwrap().ends_with("rep_menace_sold_out.json") && RepScene::Friendly.file().is_none());
        assert_eq!(rep_for_beat(90), Some(1));
        assert_eq!(rep_for_beat(120), Some(5));
        assert_eq!(rep_for_beat(95), None);
    }

    #[test]
    fn a_rep_beat_chooses_its_scene_from_the_bay_and_leaves_it_full_and_the_cold_scene_files_parse() {
        let mut s = Stock::new(2);
        s.force_from("aegis=0,prime=0.1").unwrap();
        assert_eq!(s.deliver_rep(90), Some((1, RepScene::SoldOut)));
        assert_eq!(s.level(1, 90), 1.0, "the bare bay is full after the visit");
        assert_eq!(s.deliver_rep(120), Some((5, RepScene::NotStocked)));
        assert_eq!(s.level(5, 120), 1.0);
        assert_eq!(s.deliver_rep(95), None, "not a rep's beat");
        let mut healthy = Stock::new(2);
        healthy.force_from("aegis=0.7").unwrap();
        assert_eq!(healthy.deliver_rep(90), Some((1, RepScene::Friendly)));
        for scene in [RepScene::NotStocked, RepScene::SoldOut] {
            let path = format!("{}/../../{}", env!("CARGO_MANIFEST_DIR"), scene.file().unwrap());
            let text = std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"));
            let sc = crate::cutscene::parse_scene(&text).unwrap_or_else(|e| panic!("{path}: {e}"));
            assert!(sc.actors.iter().any(|a| a.id == "rep" && a.figure.as_deref().is_some_and(|f| f.ends_with(":cold"))), "{path}: a cold rep");
        }
    }

    #[test]
    fn slots_fill_in_a_fixed_order_as_the_level_rises_and_a_full_bay_has_every_slot() {
        let hashes: Vec<f32> = (0..40).map(|i| unit(5, 9, i)).collect();
        assert!(hashes.iter().all(|h| (0.0..1.0).contains(h)));
        let mut prev: Vec<bool> = vec![false; 40];
        for step in 0..=20 {
            let level = step as f32 / 20.0;
            let now: Vec<bool> = hashes.iter().map(|h| slot_filled(level, *h)).collect();
            assert!(prev.iter().zip(&now).all(|(p, n)| !*p || *n), "a rising level only adds boxes (level {level})");
            prev = now;
        }
        assert!(prev.iter().all(|f| *f), "level 1 is every slot");
        assert!(hashes.iter().all(|h| !slot_filled(0.0, *h)), "level 0 is bare");
        let half = hashes.iter().filter(|h| slot_filled(0.5, **h)).count();
        assert!((10..=30).contains(&half), "about half at 0.5: {half}");
    }
}
