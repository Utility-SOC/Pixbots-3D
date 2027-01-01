//! The garage's parts list: what a row says, and what a click on it does (a shop part is bought with a second click, never by merely fitting it).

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

impl App {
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
            s.use_part(part, self.world.haul_mut());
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
    fn what_was_bought_outlives_the_run() {
        // the shop's list is a file of its own beside the wallet: no run save holds it, so a loss, a new game and a loaded run all find it
        let text = serde_json::to_string(&runsave::RunSave::default()).unwrap();
        assert!(!text.contains("shop") && !text.contains("money"), "{text}");
    }
}
