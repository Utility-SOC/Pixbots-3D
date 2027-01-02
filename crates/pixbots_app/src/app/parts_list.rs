//! The garage's parts list: what a row says, and what a click on it does (a shop part is bought with a second click, never by merely fitting it).

use super::frame::garage_screens::PARTS_SHOWN;
use crate::*;

/// What a click on a shop part came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum ShopClick {
    /// It is the player's already: fit it.
    Fit,
    /// The first click: nothing is paid, the row asks once more.
    Ask,
    /// This much money is missing.
    Short(u32),
    /// Paid, and this much is left.
    Bought(u32),
}

/// A click on shop part `id` at `cost`. Only the second click on the same part takes the money, and it takes exactly the price on the row.
pub(crate) fn shop_click(id: &str, cost: u32, owned: &mut std::collections::HashSet<String>, money: &mut u32, asked: &mut Option<String>) -> ShopClick {
    if owned.contains(id) {
        *asked = None;
        return ShopClick::Fit;
    }
    if *money < cost {
        *asked = None;
        return ShopClick::Short(cost - *money);
    }
    if asked.as_deref() != Some(id) {
        *asked = Some(id.to_string());
        return ShopClick::Ask;
    }
    *asked = None;
    *money -= cost;
    owned.insert(id.to_string());
    ShopClick::Bought(*money)
}

/// The button beside a shop part that is not bought yet.
pub(crate) fn price_button(id: &str, cost: u32, money: u32, asked: Option<&str>) -> String {
    if money < cost {
        format!("{cost} MONEY: {} SHORT", cost - money)
    } else if asked == Some(id) {
        format!("CLICK AGAIN: PAY {cost}")
    } else {
        format!("BUY FOR {cost} MONEY")
    }
}

/// One row of the list, the same for a shop, a found and a saved part: the name, the maker, the number of hexes, the rarity, then where it comes from.
pub(crate) fn part_row(name: &str, maker: Option<usize>, part: &pixbots_build::model::Part, from: &str) -> String {
    let maker = maker.and_then(|m| pixbots_build::partgen::MAKER_NAMES.get(m)).copied();
    // (a generated part's name begins with its maker: said once)
    let name = maker.and_then(|m| name.strip_prefix(m)).map_or(name, str::trim);
    let rarity = pixbots_sim::loot::RARITY_NAMES[part.rarity.min(4) as usize];
    format!("{name}   {}   {} HEXES   {rarity}   {from}", maker.unwrap_or("NO MAKER"), part.hexes.len()).to_uppercase()
}

/// Put what the garage remembers of the parts into the list's rows.
fn with_remembered(rows: &mut Vec<PartChoice>, s: &garage::Session) {
    let mut off: Vec<PartChoice> = Vec::new();
    for part in s.remembered().chain(&s.editor.build.parts) {
        let yours = |c: &&mut PartChoice| (c.found.is_some() || c.shop.is_some()) && c.part.same_as(part);
        if let Some(c) = rows.iter_mut().find(yours) {
            if part.grown.is_some() {
                let from = c.label.rsplit("   ").next().unwrap_or_default().to_string();
                c.part = part.clone();
                c.label = part_row(&part.name, pixbots_build::partgen::maker_of(part), part, &from);
            }
        } else if !s.on_loan && !s.editor.build.parts.iter().any(|w| w.same_as(part)) {
            let label = part_row(&part.name, pixbots_build::partgen::maker_of(part), part, "YOURS, TAKEN OFF");
            off.push(PartChoice { part: part.clone(), label, found: None, shop: None, size: false });
        }
    }
    // a raised part may be worn at any size it has had, by any bot
    for part in s.sizes() {
        let same = |p: &pixbots_build::model::Part| p.same_as(&part) && (p.rarity, &p.hexes) == (part.rarity, &part.hexes);
        if !s.on_loan && !s.editor.build.parts.iter().any(same) && !rows.iter().chain(&off).any(|c| same(&c.part)) {
            let label = part_row(&part.name, pixbots_build::partgen::maker_of(&part), &part, "YOURS, AT ANOTHER SIZE");
            off.push(PartChoice { part, label, found: None, shop: None, size: true });
        }
    }
    rows.splice(0..0, off);
}

/// The plain parts every run begins with are always there, and free: bare, so that they bring no tiles.
fn plain_parts(rows: &mut Vec<PartChoice>, s: &garage::Session, plain: pixbots_build::Build) {
    if s.on_loan {
        return;
    }
    for mut part in plain.parts {
        let same = |p: &pixbots_build::model::Part| p.same_as(&part);
        if s.editor.build.parts.iter().any(same) || rows.iter().any(|c| same(&c.part) && (c.size || c.label.ends_with("TAKEN OFF"))) {
            continue;
        }
        part.tiles.retain(|t| t.is_fixed || pixbots_build::flow::is_link(&t.tile_type));
        let label = part_row(&part.name, pixbots_build::partgen::maker_of(&part), &part, PLAIN);
        let at = rows.iter().position(|c| c.part.slot == part.slot && c.label.contains("   FROM ")).unwrap_or(rows.len());
        rows.insert(at, PartChoice { part, label, found: None, shop: None, size: false });
    }
}

const PLAIN: &str = "PLAIN, ALWAYS FREE";

impl App {
    /// The parts list with this run's own work on it: raised parts as they are now, and first the parts taken off that no other row holds (the first bot's).
    pub(crate) fn library(&self) -> Vec<PartChoice> {
        let mut rows = Self::read_library(self.world.haul(), &self.market.owned_shop);
        let Some(s) = self.session.as_ref() else { return rows };
        with_remembered(&mut rows, s);
        if let Some(plain) = resolve_build(Some("starter")) {
            plain_parts(&mut rows, s, plain);
        }
        rows
    }

    /// Which part the `k`th row on the screen is.
    pub(crate) fn parts_row(&self, k: usize) -> usize {
        let fits = match (self.flat.parts.as_ref(), self.session.as_ref()) {
            (Some(lib), Some(s)) => lib.iter().filter(|c| c.part.slot == s.tab).count(),
            _ => 0,
        };
        k + self.flat.parts_first.min(fits.saturating_sub(PARTS_SHOWN))
    }

    /// The wheel over the parts list.
    pub(crate) fn parts_wheel(&mut self, lines: f32) {
        let first = self.parts_row(0);
        self.flat.parts_first = if lines > 0.0 { first.saturating_sub(1) } else { first + 1 };
        self.flat.layout = None;
    }

    /// A click on row `i` of the parts list (or on its price): fit the part, or buy it first.
    pub(crate) fn part_row_click(&mut self, i: usize) {
        let choice = match (self.flat.parts.as_ref(), self.session.as_ref()) {
            (Some(lib), Some(s)) => lib.iter().filter(|c| c.part.slot == s.tab).nth(i).cloned(),
            _ => None,
        };
        let (Some(choice), Some(s)) = (choice, self.session.as_mut()) else {
            self.flat.parts = None;
            self.flat.layout = None;
            return;
        };
        let mut bought = None;
        // (a part out of a saved build comes with that build's layout; your own parts with the one you gave them)
        let yours = choice.found.is_some()
            || choice.shop.is_some()
            || choice.part.blocks.is_some()
            || choice.label.ends_with("YOURS, TAKEN OFF")
            || choice.label.ends_with(PLAIN);
        let parts = match choice.shop {
            None => vec![choice.part], // (a found component stays yours once fitted, like a bought one, 2026-11-27: it stays in the list)
            Some(buy) => {
                let name = buy.name.to_uppercase();
                match shop_click(buy.id, buy.cost, &mut self.market.owned_shop, &mut self.paint.money, &mut self.flat.buying) {
                    ShopClick::Fit => {}
                    ShopClick::Ask => {
                        s.message = Some((format!("{name} costs {} money: click it again to buy it", buy.cost), 0.0));
                        self.flat.layout = None;
                        return;
                    }
                    ShopClick::Short(n) => {
                        s.message = Some((format!("{name} costs {} money: you are {n} short", buy.cost), 0.0));
                        self.flat.layout = None;
                        return;
                    }
                    ShopClick::Bought(left) => {
                        save_paint(&self.paint);
                        save_owned(&self.market.owned_shop);
                        println!("[shop] bought {} for {} money, {left} left", buy.id, buy.cost);
                        bought = Some(format!("BOUGHT {name} FOR {} MONEY, {left} LEFT. IT IS YOURS IN EVERY RUN", buy.cost));
                    }
                }
                buy.parts // an arm pack fits both arms
            }
        };
        for part in parts {
            if choice.size {
                s.fit_size(part, self.world.haul_mut());
            } else if yours {
                s.refit_part(part, self.world.haul_mut());
            } else {
                s.use_part(part, self.world.haul_mut());
            }
        }
        if let Some(text) = bought {
            s.message = Some((text, 0.0));
        }
        self.refresh_player_build();
        self.flat.parts = None;
        self.flat.layout = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn one_click_buys_nothing_and_the_second_takes_exactly_the_price_on_the_row() {
        let (mut owned, mut money, mut asked) = (HashSet::new(), 1000, None);
        let mut click = |id: &str, cost, money: &mut u32| shop_click(id, cost, &mut owned, money, &mut asked);
        assert_eq!(click("ghost_pack", 600, &mut money), ShopClick::Ask);
        assert_eq!(money, 1000, "asking is free");
        assert_eq!(click("rapid_arm", 119, &mut money), ShopClick::Ask, "a click on another row starts over");
        assert_eq!(click("ghost_pack", 600, &mut money), ShopClick::Ask);
        assert_eq!(click("ghost_pack", 600, &mut money), ShopClick::Bought(400));
        assert_eq!((money, click("ghost_pack", 600, &mut money)), (400, ShopClick::Fit), "once bought it is free to fit");
        assert_eq!(click("medic_pack", 600, &mut money), ShopClick::Short(200));
        assert_eq!(click("medic_pack", 600, &mut money), ShopClick::Short(200), "however often it is clicked");
        assert_eq!(money, 400);
        assert_eq!(owned.len(), 1);
    }

    #[test]
    fn a_price_too_high_shows_before_the_click_and_a_first_click_asks() {
        assert_eq!(price_button("a", 600, 1000, None), "BUY FOR 600 MONEY");
        assert_eq!(price_button("a", 600, 1000, Some("a")), "CLICK AGAIN: PAY 600");
        assert_eq!(price_button("a", 600, 1000, Some("b")), "BUY FOR 600 MONEY");
        assert_eq!(price_button("a", 600, 450, Some("a")), "600 MONEY: 150 SHORT");
    }

    #[test]
    fn every_shop_and_found_row_names_its_maker_hexes_and_rarity_in_one_order_and_bought_ones_say_owned() {
        let haul = pixbots_sim::Haul {
            parts: (0..8).map(|m| pixbots_sim::ComponentDrop { slot: 1, rarity: 2, seed: m << 16, prefix: "Salvaged", kit: 0 }).collect(),
            ..Default::default()
        };
        let owned: HashSet<String> = ["ghost_pack".to_string()].into();
        let rows = App::read_library(&haul, &owned);
        let known: Vec<&PartChoice> = rows.iter().filter(|c| c.shop.is_some() || c.found.is_some()).collect();
        assert!(known.len() > 15, "{}", known.len());
        for c in known {
            let fields: Vec<&str> = c.label.split("   ").collect();
            assert!(pixbots_build::partgen::MAKER_NAMES.iter().any(|m| m.to_uppercase() == fields[1]), "{}", c.label);
            assert_eq!(fields[2], format!("{} HEXES", c.part.hexes.len()));
            assert_eq!(fields[3], pixbots_sim::loot::RARITY_NAMES[c.part.rarity as usize].to_uppercase());
            assert!(!c.label.contains(".99") && !c.label.contains(".95") && c.label.len() <= 90, "{}", c.label);
            assert_eq!(c.label.contains("OWNED"), c.shop.as_ref().is_some_and(|b| b.id == "ghost_pack"), "{}", c.label);
        }
    }

    #[test]
    fn a_part_of_the_first_bot_taken_off_stays_in_the_list_and_a_raised_one_shows_what_it_is_now() {
        let b = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let mut haul = pixbots_sim::Haul {
            parts: vec![pixbots_sim::ComponentDrop { slot: 0, rarity: 2, seed: 5, prefix: "Salvaged", kit: 0 }],
            scrap: 10_000,
            ..Default::default()
        };
        let mut s = garage::Session::new(b);
        let list = |haul: &pixbots_sim::Haul, s: &garage::Session| {
            let mut rows = App::read_library(haul, &HashSet::new());
            with_remembered(&mut rows, s);
            rows
        };
        let first = list(&haul, &s);
        assert!(!first[0].label.contains("TAKEN OFF"), "what is worn is not listed as taken off");
        let found = first[0].part.clone();
        s.refit_part(found.clone(), &mut haul);
        assert!(list(&haul, &s)[0].label.ends_with("YOURS, TAKEN OFF"));
        for _ in 0..2 {
            s.apply(garage::GarageAction::RaisePart, None, &mut haul);
        }
        let rows = list(&haul, &s);
        let row = rows.iter().find(|c| c.found.is_some()).unwrap();
        assert!(row.part.rarity == 3 && row.label.contains("LEGENDARY") && row.label.contains("FOUND"), "{}", row.label);
        let of_it: Vec<&PartChoice> = rows.iter().filter(|c| c.part.same_as(&found)).collect();
        assert_eq!(of_it.iter().filter(|c| !c.size).count(), 1, "the part itself is one row");
        assert!(of_it.iter().any(|c| c.size && c.part.rarity == 2 && c.label.ends_with("AT ANOTHER SIZE")), "and the size it had is offered too");
    }

    #[test]
    fn the_plain_parts_are_always_offered_once_and_bring_no_tiles() {
        let plain = pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap();
        let mut s = garage::Session::new(plain.clone());
        let rows = |s: &garage::Session| {
            let mut rows = Vec::new();
            plain_parts(&mut rows, s, plain.clone());
            rows
        };
        assert!(rows(&s).is_empty(), "what is worn is not offered again");
        s.editor.build.parts.clear();
        let all = rows(&s);
        assert_eq!(all.len(), plain.parts.len());
        for c in &all {
            assert!(c.label.ends_with(PLAIN), "{}", c.label);
            assert!(c.part.tiles.iter().all(|t| t.is_fixed || pixbots_build::flow::is_link(&t.tile_type)), "{}", c.label);
        }
        s.on_loan = true;
        assert!(rows(&s).is_empty(), "not on a bot on loan");
    }

    #[test]
    fn what_was_bought_outlives_the_run() {
        // the shop's list is a file of its own beside the wallet: no run save holds it, so a loss, a new game and a loaded run all find it
        let text = serde_json::to_string(&runsave::RunSave::default()).unwrap();
        assert!(!text.contains("shop") && !text.contains("money"), "{text}");
    }
}
