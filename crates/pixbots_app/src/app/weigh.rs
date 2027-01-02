//! Before every tournament: does the bot fit the league, does the player want to enter at all, or skip this one (the owner, 2027-01-01: "I kinda want to
//! be able to skip a tournament if I am just in the groove and don't want to rebuild my bot").

use crate::*;

/// What happens next on the way to a tournament.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(crate) enum Gate {
    /// Put these cards up.
    Ask(WeighIn),
    /// The cards are up, or the player is building.
    Wait,
    /// On to the tournament.
    Go,
    /// Nobody is there to choose, and the bot is too big: the loaned one.
    Spares,
}

/// `fits`: the bot is within the league's limit. `loaned`: it is the spares. `alone`: the game plays by itself. `start`: Start was pressed in the garage.
pub(crate) fn gate(now: WeighIn, fits: bool, loaned: bool, alone: bool, start: bool) -> Gate {
    match (now, fits) {
        (_, true) if alone => Gate::Go,
        (_, false) if alone => Gate::Spares,
        (WeighIn::Entered, true) => Gate::Go,
        (WeighIn::No, true) if loaned => Gate::Go, // (they chose the loan, and have built it out)
        (WeighIn::Fitting, true) if start => Gate::Go,
        (WeighIn::Fitting, _) if !start => Gate::Wait,
        (WeighIn::Offer, true) | (WeighIn::Ask, false) => Gate::Wait,
        (_, true) => Gate::Ask(WeighIn::Offer),
        (_, false) => Gate::Ask(WeighIn::Ask),
    }
}

const LOAN: &str = "YOUR BOT IS PUT ASIDE, UNTOUCHED, AND COMES BACK AFTER";

/// What the cards before a tournament say: `weight` is the bot's size and the league's limit, `other` another built bot that fits it.
pub(crate) fn cards(now: WeighIn, weight: (u32, u32), wave: u32, league: &str, other: Option<&str>, keys: [String; 4]) -> (String, Vec<draft::Card>) {
    let (have, cap) = weight;
    let [a, b, c, d] = keys;
    let card = |key, rarity, name: &str, kind: &str, text: String| draft::Card { key, rarity, rarity_name: name.into(), kind: kind.into(), text };
    let skip = |key| {
        let text = format!("NO COST, NO PRIZE. ON TO WAVE {}; THE NEXT IS AFTER WAVE {}", wave + 1, wave + 25);
        card(key, 1, "NOT NOW", "SKIP THIS ONE", text)
    };
    if now == WeighIn::Offer {
        let enter = card(a, 3, "YOUR OWN BOT", "ENTER", format!("IT FITS: {have}, AND THE MOST IS {cap}"));
        return (format!("TOURNAMENT: {}", league.to_uppercase()), vec![enter, skip(b)]);
    }
    if let Some(name) = other {
        let cards = vec![
            card(a, 3, "IT FITS", &format!("USE {name}"), "YOUR OTHER BOT, FOR THIS TOURNAMENT. THIS ONE COMES BACK AFTER".into()),
            card(b, 0, "A LOANED BOT", "PLAY ON SPARES", LOAN.into()),
            skip(c),
            draft::Card { key: d, kind: "FIT SMALLER PARTS".into(), ..Default::default() },
        ];
        return (format!("TOO BIG FOR THIS TOURNAMENT: {have}, AND THE MOST IS {cap}"), cards);
    }
    let cards = vec![
        card(a, 3, "YOUR OWN BOT", "FIT SMALLER PARTS", "TO THE GARAGE: SWAP A PART OR TWO FOR SMALLER ONES, THEN START".into()),
        card(b, 0, "A LOANED BOT", "PLAY ON SPARES", LOAN.into()),
        skip(c),
    ];
    (format!("TOO BIG FOR THIS TOURNAMENT: {have}, AND THE MOST IS {cap}"), cards)
}

impl App {
    /// Whether the cards before a tournament are up.
    pub(crate) fn weigh_open(&self) -> bool {
        matches!(self.cup.weigh, WeighIn::Ask | WeighIn::Offer)
            && self.net.range.is_none()
            && self.story.cutscene.is_none()
            && self.photo.is_none()
            && !self.in_ui_menu()
    }

    /// Ask, wait or go on, before the tournament after `wave`. True: start it now.
    pub(super) fn weigh_in(&mut self, wave: u32) -> bool {
        // (a bot's size against the league's: the user, 2026-11-29. A bot over it is asked about, never swapped unasked)
        if let (Some(info), Some(b)) = (pixbots_tournament::tournament_after_wave(wave), self.build.as_ref()) {
            let (have, cap) = (pixbots_build::displacement::of(b), pixbots_build::displacement::budget(info.rarity));
            self.cup.weight = (have, cap);
            let alone = self.autopilot || self.args.run.championship_auto;
            let fitting = self.cup.weigh == WeighIn::Fitting;
            let start = fitting && std::mem::take(&mut self.cup.start);
            match gate(self.cup.weigh, have <= cap, self.cup.loan.is_some(), alone, start) {
                Gate::Go => {}
                Gate::Spares => {
                    self.saddle_with_spares(info.rarity, wave);
                    self.garage = false;
                }
                Gate::Ask(cards) => {
                    println!("[tournament] wave {wave}: size {have}, the {}'s most is {cap}: asking", pixbots_tournament::schedule::league_name(&info));
                    self.cup.weigh = cards;
                    self.draft.shown = 0.0;
                    self.world.set_wave_hold(true);
                    return false;
                }
                Gate::Wait => {
                    self.world.set_wave_hold(true);
                    return false;
                }
            }
        }
        self.cup.weigh = WeighIn::No;
        true
    }

    /// Answer the cards: enter or skip for a bot that fits; the garage, the loaned bot or skip for one that does not.
    pub(super) fn weigh_pick(&mut self, k: Option<usize>) {
        if self.draft.shown < draft::FRESH_SECONDS {
            return;
        }
        self.take_confirm();
        let wave = self.world.director().wave;
        let other = self.other_bot().map(|b| b.0);
        // (with a bot that fits, its card comes first and the garage is the row under them)
        let k = match (self.cup.weigh, other, k) {
            (WeighIn::Ask, Some(i), Some(0)) => {
                let was = self.session.as_ref().map(|s| s.bots.on);
                if self.use_bot(i) {
                    self.cup.level_bot = was;
                    self.cup.weigh = WeighIn::Entered;
                    self.draft.shown = 0.0;
                }
                return;
            }
            (WeighIn::Ask, Some(_), None) => Some(0),
            _ => k,
        };
        match (self.cup.weigh, k) {
            (WeighIn::Offer, Some(0)) => {
                self.cup.weigh = WeighIn::Entered;
                self.draft.shown = 0.0;
            }
            (WeighIn::Offer, Some(1)) | (WeighIn::Ask, Some(2)) => self.skip_tournament(wave),
            (WeighIn::Ask, Some(0)) => {
                self.cup.weigh = WeighIn::Fitting;
                self.cup.start = false;
                self.garage = true;
                self.world.note_garage_visit();
                self.hud.toasts.push(("SWAP IN SMALLER PARTS (PARTS), THEN PRESS START".to_string(), 1, 0.0));
            }
            (WeighIn::Ask, Some(1)) => {
                if let Some(info) = pixbots_tournament::tournament_after_wave(wave) {
                    self.cup.weigh = WeighIn::No;
                    self.saddle_with_spares(info.rarity, wave);
                }
            }
            _ => {}
        }
    }

    /// The first other bot that this tournament's league takes, and its name.
    pub(super) fn other_bot(&self) -> Option<(usize, String)> {
        let info = pixbots_tournament::tournament_after_wave(self.world.director().wave)?;
        let s = self.session.as_ref().filter(|s| !s.on_loan)?;
        s.bot_that_fits(info.rarity).map(|i| (i, s.bots.names[i].clone()))
    }

    /// Not this time: nothing is staked, lost, won or written down, and the next wave follows.
    fn skip_tournament(&mut self, wave: u32) {
        println!("[tournament] wave {wave}: skipped");
        self.cup.wave_done = wave;
        self.cup.weigh = WeighIn::No;
        self.cup.start = false;
        self.spares_back();
        self.level_bot_back();
        self.world.set_wave_hold(false);
        self.hud.toasts.push((format!("TOURNAMENT SKIPPED: THE NEXT ONE IS AFTER WAVE {}", wave + 25), 1, 0.0));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use WeighIn::*;

    #[test]
    fn every_tournament_is_asked_about_and_only_a_choice_starts_or_skips_it() {
        // a bot that fits: asked, it waits however long and whatever Start does, then goes once entered
        assert_eq!(gate(No, true, false, false, false), Gate::Ask(Offer));
        assert_eq!(gate(Offer, true, false, false, false), Gate::Wait);
        assert_eq!(gate(Offer, true, false, false, true), Gate::Wait, "never by Start alone");
        assert_eq!(gate(Entered, true, false, false, false), Gate::Go);
        // too big: asked, sent to build, and asked again while it is still too big; Start is the yes once it fits
        assert_eq!(gate(No, false, false, false, false), Gate::Ask(Ask));
        assert_eq!(gate(Ask, false, false, false, true), Gate::Wait);
        assert_eq!(gate(Fitting, false, false, false, false), Gate::Wait);
        assert_eq!(gate(Fitting, false, false, false, true), Gate::Ask(Ask));
        assert_eq!(gate(Fitting, true, false, false, false), Gate::Wait);
        assert_eq!(gate(Fitting, true, false, false, true), Gate::Go);
        // the bot changed size under the cards: the other cards
        assert_eq!(gate(Offer, false, false, false, false), Gate::Ask(Ask));
        assert_eq!(gate(Ask, true, false, false, false), Gate::Ask(Offer));
        // the loaned bot was chosen already; one built out too big is asked about
        assert_eq!(gate(No, true, true, false, false), Gate::Go);
        assert_eq!(gate(No, false, true, false, false), Gate::Ask(Ask));
        // with nobody at the keys, as before
        for w in [No, Ask, Offer, Entered, Fitting] {
            assert_eq!((gate(w, true, false, true, false), gate(w, false, false, true, false)), (Gate::Go, Gate::Spares));
        }
    }

    #[test]
    fn both_sets_of_cards_can_skip() {
        let keys = || ["1", "2", "3", "4"].map(String::from);
        for (now, n) in [(Offer, 2), (Ask, 3)] {
            let (_, c) = cards(now, (1234, 1000), 9975, "Mythic Grand Championship", None, keys());
            assert_eq!((c.len(), c[n - 1].kind.as_str()), (n, "SKIP THIS ONE"));
            assert!(c[n - 1].text.contains("WAVE 9976") && c[n - 1].text.contains("WAVE 10000"));
        }
    }
}
