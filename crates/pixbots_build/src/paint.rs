//! The paint shop: pots of paint bought with money, and a three-zone paint scheme for the player's bot.
//!
//! The starter bot comes in grey primer. Paint is a craft with three zones, as a hobbyist would split a model: the **main** colour (torso, arms, head), the
//! **limbs** colour (legs and backpack) and the **trim** (crests, shoulders, shield rims). A pot is bought once with money (never Scrap: money buys looks,
//! Scrap makes things better) and is then the player's for good. **Quick Paint** applies a whole livery in one go, buying whichever pots of it are missing.
//! Paint only changes the look: no hit box, mass, energy or sim state, so the perf hash cannot move.
//!
//! The shop's state is a few lines of text (`Shop::encode`/`parse`, kept in `<data>/paint.txt` by the app). Money is earned per wave cleared
//! (`Shop::earn_for_wave`) whether or not the shop is open yet; the shop opens at wave 20 with the story's paint tutorial.

use crate::chassis::Palette;

/// One pot of paint. `price` is in money; the first pot (primer) is free and always owned.
pub struct Pot {
    pub id: &'static str,
    pub name: &'static str,
    pub rgb: [u8; 3],
    pub price: u32,
}

macro_rules! pot {
    ($id:expr, $name:expr, $r:expr, $g:expr, $b:expr, $p:expr) => {
        Pot { id: $id, name: $name, rgb: [$r, $g, $b], price: $p }
    };
}

/// The paint rack, cheapest and plainest first. Names are ours (no trade names).
pub const POTS: [Pot; 28] = [
    pot!("primer", "PRIMER GREY", 143, 153, 171, 0),
    pot!("bone", "BONE WHITE", 226, 218, 196, 10),
    pot!("ink", "INK BLACK", 34, 35, 42, 10),
    pot!("cherry", "CHERRY RED", 190, 38, 44, 10),
    pot!("blaze", "BLAZE ORANGE", 232, 112, 28, 10),
    pot!("sun", "SUNFLOWER", 238, 196, 40, 10),
    pot!("moss", "MOSS GREEN", 92, 128, 54, 10),
    pot!("pond", "POND GREEN", 40, 112, 90, 10),
    pot!("sky", "SKY BLUE", 96, 170, 226, 10),
    pot!("navy", "NAVY", 34, 52, 118, 10),
    pot!("grape", "GRAPE", 112, 62, 160, 10),
    pot!("rose", "ROSE PINK", 232, 120, 164, 10),
    pot!("olive", "OLIVE DRAB", 104, 108, 62, 20),
    pot!("sand", "DESERT SAND", 196, 170, 118, 20),
    pot!("slate", "SLATE", 84, 96, 110, 20),
    pot!("rust", "RUST", 148, 72, 40, 20),
    pot!("teal", "DEEP TEAL", 22, 96, 108, 20),
    pot!("plum", "PLUM", 98, 38, 84, 20),
    pot!("lime", "ACID LIME", 170, 220, 40, 25),
    pot!("magenta", "HOT MAGENTA", 214, 30, 132, 25),
    pot!("gunmetal", "GUNMETAL", 70, 76, 86, 40),
    pot!("silver", "BRIGHT SILVER", 205, 210, 220, 40),
    pot!("brass", "BRASS", 190, 154, 70, 45),
    pot!("copper", "COPPER", 196, 112, 72, 45),
    pot!("gold", "GOLD", 232, 186, 48, 75),
    pot!("pearl", "PEARL", 238, 236, 244, 75),
    pot!("midnight", "MIDNIGHT", 18, 22, 52, 75),
    pot!("blood", "DEEP CRIMSON", 112, 14, 28, 75),
];

/// A whole scheme in one click: three pot ids (main, limbs, trim).
pub struct Livery {
    pub id: &'static str,
    pub name: &'static str,
    pub pots: [&'static str; 3],
}

/// Quick Paint liveries: one per maker (their house colours), then a few of the shop's own. A maker's pots stand in the order of its kit's own
/// three colours (`KitDef::palette`), which they replace: Shadow's black plates are its third, Prime's yellow its first.
pub const LIVERIES: [Livery; 12] = [
    Livery { id: "farsight", name: "FARSIGHT TACTICAL", pots: ["olive", "sand", "ink"] },
    Livery { id: "aegis", name: "AEGIS RANGE", pots: ["navy", "slate", "sun"] },
    Livery { id: "shadow", name: "SHADOW CELL", pots: ["gold", "grape", "ink"] },
    Livery { id: "velocity", name: "VELOCITY WORKS", pots: ["bone", "sky", "blaze"] },
    Livery { id: "keeneye", name: "KEENEYE DECO", pots: ["teal", "bone", "brass"] },
    Livery { id: "prime", name: "PRIME CIRCUIT", pots: ["sun", "gunmetal", "ink"] },
    Livery { id: "gridwork", name: "GRIDWORK", pots: ["ink", "cherry", "ink"] },
    Livery { id: "heartwood", name: "HEARTWOOD", pots: ["moss", "rust", "gold"] },
    Livery { id: "ember", name: "EMBER", pots: ["blaze", "ink", "sun"] },
    Livery { id: "tidal", name: "TIDAL", pots: ["pond", "navy", "pearl"] },
    Livery { id: "gala", name: "GALA NIGHT", pots: ["midnight", "plum", "gold"] },
    Livery { id: "candy", name: "CANDY SHOP", pots: ["rose", "sky", "lime"] },
];

pub const ZONES: [&str; 3] = ["MAIN", "LIMBS", "TRIM"];
pub const ZONE_KEYS: [&str; 3] = ["main", "limbs", "trim"];

/// Money for clearing a wave: 20 and 2 more each wave, and no more than 120 from wave 50 on (the owner, 2026-12-31: "money rate should be lower, and
/// paint should be cheaper"). It was 20 + 5 a wave without an end: 104,500 by wave 200, and nothing in the shop costs over a thousand. Now a whole run
/// to wave 25 pays 1,150, to 50 3,550, to 100 9,550 and to 200 21,550: a shop part is a choice, a few waves' saving, and a pot is small change.
pub fn earn_for_wave(wave: u32) -> u32 {
    20 + 2 * wave.min(50)
}

/// The wave at which the paint shop opens (the story's paint tutorial).
pub const OPENS_AT_WAVE: u32 = 20;

pub fn pot_index(id: &str) -> Option<usize> {
    POTS.iter().position(|p| p.id == id)
}

/// The player's paint shop: money, owned pots, the scheme worn, whether the shop is open.
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub struct Shop {
    pub money: u32,
    /// Bought pots (indices into `POTS`; primer is always owned and not listed).
    pub owned: Vec<usize>,
    /// The pot worn in each zone (main, limbs, trim); None is the grey primer.
    pub scheme: [Option<usize>; 3],
    pub open: bool,
}

impl Shop {
    pub fn owns(&self, pot: usize) -> bool {
        pot == 0 || self.owned.contains(&pot)
    }

    /// Money earned by clearing `wave`; opens the shop from `OPENS_AT_WAVE` on.
    pub fn on_wave_cleared(&mut self, wave: u32) -> u32 {
        let n = earn_for_wave(wave);
        self.money = self.money.saturating_add(n);
        if wave >= OPENS_AT_WAVE {
            self.open = true;
        }
        n
    }

    /// The armour colours of the current scheme (grey primer where nothing is painted).
    pub fn palette(&self) -> Palette {
        let col = |z: usize| {
            let p = &POTS[self.scheme[z].unwrap_or(0)];
            [p.rgb[0] as f32 / 255.0, p.rgb[1] as f32 / 255.0, p.rgb[2] as f32 / 255.0]
        };
        if self.scheme == [None; 3] {
            return Palette::STEEL;
        }
        Palette { primary: col(0), secondary: col(1), accent: col(2) }
    }

    pub fn describe(&self) -> String {
        (0..3).map(|z| format!("{} {}", ZONES[z], POTS[self.scheme[z].unwrap_or(0)].name)).collect::<Vec<_>>().join("  ")
    }

    fn buy(&mut self, pot: usize) -> bool {
        if self.owns(pot) {
            return true;
        }
        let price = POTS[pot].price;
        if self.money < price {
            return false;
        }
        self.money -= price;
        self.owned.push(pot);
        true
    }

    /// Step one zone to the next pot it can have: an owned pot, or one the player can afford (bought on the way). Returns what happened.
    pub fn cycle_zone(&mut self, zone: usize) -> Result<String, String> {
        if !self.open {
            return Err("THE PAINT SHOP OPENS AT WAVE 20".into());
        }
        let zone = zone.min(2);
        let cur = self.scheme[zone].unwrap_or(0);
        for step in 1..=POTS.len() {
            let next = (cur + step) % POTS.len();
            if self.owns(next) {
                self.scheme[zone] = if next == 0 { None } else { Some(next) };
                return Ok(format!("{} {} (OWNED)", ZONES[zone], POTS[next].name));
            }
            if self.money >= POTS[next].price {
                let price = POTS[next].price;
                self.buy(next);
                self.scheme[zone] = Some(next);
                return Ok(format!("{} {}  -{} ({} LEFT)", ZONES[zone], POTS[next].name, price, self.money));
            }
        }
        Err("NO POT WITHIN YOUR MONEY".into())
    }

    fn livery_pots(l: &Livery) -> [usize; 3] {
        [0, 1, 2].map(|i| pot_index(l.pots[i]).unwrap_or(0))
    }

    /// What it would cost to wear a livery now (its missing pots).
    pub fn livery_cost(&self, l: &Livery) -> u32 {
        let mut cost = 0;
        let mut seen: Vec<usize> = Vec::new();
        for p in Self::livery_pots(l) {
            if !self.owns(p) && !seen.contains(&p) {
                cost += POTS[p].price;
                seen.push(p);
            }
        }
        cost
    }

    /// Quick Paint: wear the next livery after the current scheme's that the player can afford (buying its missing pots), skipping any that are too dear.
    pub fn quick_paint(&mut self) -> Result<String, String> {
        if !self.open {
            return Err("THE PAINT SHOP OPENS AT WAVE 20".into());
        }
        let worn = LIVERIES.iter().position(|l| Self::livery_pots(l).map(|p| if p == 0 { None } else { Some(p) }) == self.scheme);
        let start = worn.map_or(0, |i| i + 1);
        for step in 0..LIVERIES.len() {
            let i = (start + step) % LIVERIES.len();
            let l = &LIVERIES[i];
            if worn == Some(i) {
                continue;
            }
            let cost = self.livery_cost(l);
            if cost <= self.money {
                let pots = Self::livery_pots(l);
                for p in pots {
                    self.buy(p);
                }
                self.scheme = pots.map(|p| if p == 0 { None } else { Some(p) });
                return Ok(if cost == 0 { l.name.to_string() } else { format!("{}  -{} ({} LEFT)", l.name, cost, self.money) });
            }
        }
        Err("NO LIVERY WITHIN YOUR MONEY".into())
    }

    /// Wear a scheme directly, for `--paint main,limbs,trim` (pot ids; `-` or `primer` is the primer). Free: it is a test and screenshot switch.
    pub fn force(&mut self, spec: &str) {
        for (z, id) in spec.split(',').map(str::trim).take(3).enumerate() {
            self.scheme[z] = pot_index(id).filter(|i| *i != 0);
            if let Some(p) = self.scheme[z] {
                if !self.owned.contains(&p) {
                    self.owned.push(p);
                }
            }
        }
        self.open = true;
    }

    /// `money 120`, `open 1`, `own cherry,gold`, `scheme cherry,-,gold`: one per line, unknown lines ignored.
    pub fn parse(text: &str) -> Shop {
        let mut s = Shop::default();
        for line in text.lines() {
            let (k, v) = line.split_once(' ').unwrap_or((line, ""));
            match k {
                "money" => s.money = v.trim().parse().unwrap_or(0),
                "open" => s.open = v.trim() == "1",
                "own" => s.owned = v.split(',').filter_map(|id| pot_index(id.trim())).filter(|i| *i != 0).collect(),
                "scheme" => {
                    for (z, id) in v.split(',').map(str::trim).take(3).enumerate() {
                        s.scheme[z] = pot_index(id).filter(|i| *i != 0);
                    }
                }
                _ => {}
            }
        }
        s.owned.sort_unstable();
        s.owned.dedup();
        for z in 0..3 {
            if let Some(p) = s.scheme[z] {
                if !s.owned.contains(&p) {
                    s.owned.push(p); // never wear a pot that is not owned
                }
            }
        }
        s
    }

    pub fn encode(&self) -> String {
        let own = self.owned.iter().map(|i| POTS[*i].id).collect::<Vec<_>>().join(",");
        let scheme = self.scheme.iter().map(|p| p.map_or("-", |i| POTS[i].id)).collect::<Vec<_>>().join(",");
        format!("money {}\nopen {}\nown {}\nscheme {}\n", self.money, self.open as u8, own, scheme)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn open(money: u32) -> Shop {
        Shop { money, open: true, ..Default::default() }
    }

    #[test]
    fn ids_are_unique_and_primer_is_free_and_first() {
        for (i, p) in POTS.iter().enumerate() {
            assert!(POTS.iter().skip(i + 1).all(|q| q.id != p.id), "duplicate pot {}", p.id);
        }
        assert_eq!((POTS[0].id, POTS[0].price), ("primer", 0));
        for l in &LIVERIES {
            for id in l.pots {
                assert!(pot_index(id).is_some(), "livery {} uses unknown pot {id}", l.id);
            }
        }
    }

    #[test]
    fn a_shop_part_takes_a_few_waves_saving_and_paint_is_small_change() {
        let run = |to: u32| (1..=to).map(earn_for_wave).sum::<u32>();
        assert_eq!([25, 50, 100, 200].map(run), [1150, 3550, 9550, 21550]);
        let items = crate::catalog::all();
        let (least, most) = (items.iter().map(|i| i.cost()).min().unwrap(), items.iter().map(|i| i.cost()).max().unwrap());
        for wave in [20, 50, 100] {
            let pay = earn_for_wave(wave);
            assert!(most >= 4 * pay && most <= 12 * pay, "wave {wave}: the dearest part ({most}) is saved up for, in {} waves", most / pay);
        }
        let dearest_pot = POTS.iter().map(|p| p.price).max().unwrap();
        assert!(dearest_pot < least, "the dearest pot ({dearest_pot}) costs less than the cheapest part ({least})");
    }

    #[test]
    fn every_maker_has_a_livery() {
        for m in crate::stock::NAMES {
            assert!(LIVERIES.iter().any(|l| l.id == m), "no livery for {m}");
        }
    }

    /// The owner, 2026-12-31: "the colors for prime and shadow and gridwork are wrong". Prime is construction yellow, charcoal and black; Shadow
    /// black, violet and gold; Gridwork black and red, its amber glow being the kit's own.
    #[test]
    fn prime_shadow_and_gridwork_wear_the_colours_their_kits_were_made_in() {
        for id in ["prime", "shadow", "gridwork"] {
            let kit = crate::kit::by_id(id).unwrap();
            let l = LIVERIES.iter().find(|l| l.id == id).unwrap();
            for (own, pot) in kit.palette.iter().zip(l.pots) {
                let Some(own) = own else { continue };
                let rgb = POTS[pot_index(pot).unwrap()].rgb.map(|c| c as f32 / 255.0);
                let off = (0..3).map(|k| (own[k] - rgb[k]).abs()).fold(0.0, f32::max);
                assert!(off < 0.2, "{id}: {pot} is not the kit's {own:?}");
            }
        }
    }

    #[test]
    fn the_shop_is_closed_until_wave_twenty_but_money_still_comes_in() {
        let mut s = Shop::default();
        assert!(s.cycle_zone(0).is_err());
        assert!(s.quick_paint().is_err());
        for w in 1..20 {
            s.on_wave_cleared(w);
        }
        assert!(!s.open);
        assert!(s.money > 700, "by wave 19 the rack is in reach: {}", s.money);
        s.on_wave_cleared(20);
        assert!(s.open);
    }

    #[test]
    fn cycling_a_zone_buys_the_next_pot_once_and_never_overspends() {
        let mut s = open(25);
        let m = s.cycle_zone(0).unwrap();
        assert!(m.contains("BONE WHITE") && m.contains("-10"), "{m}");
        assert_eq!((s.money, s.scheme[0]), (15, Some(1)));
        s.cycle_zone(0).unwrap();
        assert_eq!(s.money, 5, "second pot bought");
        // 5 left: the next pots cost 10 and more, so cycling skips on to what it can have (the primer, owned) and wraps
        let m = s.cycle_zone(0).unwrap();
        assert!(m.contains("PRIMER") && s.scheme[0].is_none(), "{m}");
        // owned pots are free to come back to
        s.cycle_zone(0).unwrap();
        assert_eq!(s.money, 5);
        assert_eq!(s.scheme[0], Some(1));
        let mut broke = open(0);
        broke.cycle_zone(1).unwrap(); // wraps to the primer it owns
        assert!(broke.scheme[1].is_none() && broke.money == 0);
    }

    #[test]
    fn quick_paint_buys_the_missing_pots_and_walks_the_liveries() {
        let mut s = open(1000);
        let m = s.quick_paint().unwrap();
        assert!(m.contains("FARSIGHT"), "{m}");
        let cost = 1000 - s.money;
        assert_eq!(cost, POTS[pot_index("olive").unwrap()].price + POTS[pot_index("sand").unwrap()].price + POTS[pot_index("ink").unwrap()].price);
        let m = s.quick_paint().unwrap();
        assert!(m.contains("AEGIS"), "next livery: {m}");
        // a livery of pots already owned is free
        let mut rich = open(10_000);
        for _ in 0..LIVERIES.len() {
            rich.quick_paint().unwrap();
        }
        let before = rich.money;
        rich.quick_paint().unwrap();
        assert_eq!(rich.money, before, "every pot is already owned");
        let mut poor = open(15);
        assert!(poor.quick_paint().is_err(), "nothing affordable");
        assert_eq!(poor.money, 15);
    }

    #[test]
    fn the_palette_follows_the_scheme_and_unpainted_is_the_original_steel() {
        let mut s = open(0);
        assert_eq!(s.palette(), Palette::STEEL);
        s.force("cherry,-,gold");
        let p = s.palette();
        assert!(p.primary[0] > 0.7 && p.primary[1] < 0.2, "cherry");
        assert_eq!(p.secondary[0], POTS[0].rgb[0] as f32 / 255.0, "limbs stay primer");
        assert!(p.accent[0] > 0.85 && p.accent[2] < 0.3, "gold");
    }

    #[test]
    fn the_shop_round_trips_through_text_and_never_wears_an_unowned_pot() {
        let mut s = open(77);
        s.quick_paint().ok();
        s.cycle_zone(2).ok();
        let back = Shop::parse(&s.encode());
        s.owned.sort_unstable(); // (bought in any order, kept sorted)
        assert_eq!(back, s);
        let cheat = Shop::parse("money 5\nopen 1\nscheme gold,-,nonsense\nrubbish line\n");
        assert!(cheat.owns(pot_index("gold").unwrap()), "a worn pot is owned");
        assert_eq!(cheat.scheme[2], None);
        assert_eq!(Shop::parse("").money, 0);
    }
}
