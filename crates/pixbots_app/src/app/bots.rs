//! The player's bots in the app: the BOTS sheet, the question before something other bots use is given up, and a tournament played with another bot.

use crate::garage::ask::What;
use crate::garage::bots::{self, PLACES};
use crate::garage::sheet::{self, Act, Sheet};
use crate::*;

/// The BOTS sheet while it is open: the place whose name is being typed, and the one whose TAKE IT APART was pressed once.
#[derive(Clone, Debug, Default)]
pub(crate) struct BotsOpen {
    pub(crate) naming: Option<(usize, String)>,
    pub(crate) sure: Option<usize>,
}

impl App {
    /// The kits and paint the bot on the bench wears, as text.
    fn looks(&self) -> (String, String) {
        let paint = self.paint.encode().lines().find(|l| l.starts_with("scheme ")).unwrap_or_default().to_string();
        (self.wear.kit_pick.encode(), paint)
    }

    fn wear_looks(&mut self, kit: &str, paint: &str) {
        self.wear.kit_pick = pixbots_build::kit::KitSet::parse(kit);
        save_kit(&self.wear.kit_pick);
        self.paint.scheme = pixbots_build::paint::Shop::parse(paint).scheme;
        save_paint(&self.paint);
        for v in self.views.iter_mut().filter(|v| v.kind == 0) {
            v.dirty = true;
        }
    }

    /// The next tournament from this wave on.
    fn next_cup(&self) -> Option<sheet::Next> {
        let now = self.world.director().wave.max(1);
        let wave = now.next_multiple_of(25);
        let wave = if self.cup.wave_done == wave { wave + 25 } else { wave };
        let info = pixbots_tournament::tournament_after_wave(wave)?;
        Some(sheet::Next { wave, league: pixbots_tournament::schedule::league_name(&info), most: pixbots_build::displacement::budget(info.rarity) })
    }

    /// The size of the bot on the bench against the next tournament's limit, for the button that opens the sheet.
    pub(crate) fn size_label(&self) -> Option<String> {
        let s = self.session.as_ref().filter(|s| !s.in_drone() && !s.on_loan && self.bay.editing_slot.is_none())?;
        let name = &s.bots.names[s.bots.on];
        Some(self.next_cup().map_or(name.clone(), |n| format!("{name}: {}", sheet::against(s.size, n.most))))
    }

    /// The sheet that is up, if one is: the question before the bots.
    pub(crate) fn sheet(&self, window: (f32, f32), cursor: [f32; 2]) -> Option<Sheet> {
        let s = self.session.as_ref()?;
        if let Some(ask) = &s.ask {
            return Some(ask.sheet(window, cursor));
        }
        let open = self.flat.bots.as_ref()?;
        let places: [sheet::Place; PLACES] = std::array::from_fn(|i| {
            let typed = open.naming.as_ref().filter(|n| n.0 == i).map(|n| n.1.clone());
            sheet::Place {
                naming: typed.is_some(),
                name: typed.unwrap_or_else(|| s.bots.names[i].clone()),
                on_bench: i == s.bots.on,
                size: if i == s.bots.on { Some(s.size) } else { s.bot_size(i) },
                sure: open.sure == Some(i),
            }
        });
        Some(sheet::bots(&places, self.next_cup().as_ref(), window, cursor))
    }

    /// Put bot `i` on the bench, with its kits and paint.
    pub(crate) fn use_bot(&mut self, i: usize) -> bool {
        let looks = self.looks();
        let Some(s) = self.session.as_mut() else { return false };
        let next = s.bot_looks(i).map(|(k, p)| (k.to_string(), p.to_string()));
        if !s.switch_bot(i, looks, self.world.haul_mut()) {
            return false;
        }
        if let Some(m) = &s.message {
            println!("[bots] {}", m.0);
        }
        if let Some((kit, paint)) = next {
            self.wear_looks(&kit, &paint);
        }
        self.flat.popup = None;
        self.flat.parts = None;
        self.refresh_player_build();
        true
    }

    /// The maker's plain first bot, the smallest there is: within every league's limit.
    fn small_bot(&self) -> Option<pixbots_build::Build> {
        let base = resolve_build(Some("starter"))?;
        let maker = load_pick().map(|p| p.0);
        let own = maker.map(|m| newgame::starting_build_for_maker(&base, 0, m)).filter(|b| pixbots_build::displacement::fits(b, 0));
        Some(own.unwrap_or(base))
    }

    pub(crate) fn sheet_act(&mut self, a: Act) {
        self.flat.layout = None;
        if self.session.as_ref().is_some_and(|s| s.ask.is_some()) {
            self.answer_question(a);
            return;
        }
        if let Some((i, name)) = self.flat.bots.as_mut().and_then(|b| b.naming.take()) {
            let name = bots::tidy_name(&name).trim().to_string();
            if let Some(s) = self.session.as_mut().filter(|_| !name.is_empty()) {
                s.bots.names[i] = name;
            }
            if a == Act::Name(i) {
                return;
            }
        }
        let sure = self.flat.bots.as_mut().and_then(|b| b.sure.take());
        match a {
            Act::Close => self.flat.bots = None,
            Act::Name(i) => {
                if let (Some(b), Some(s)) = (self.flat.bots.as_mut(), self.session.as_ref()) {
                    b.naming = Some((i, s.bots.names[i].clone()));
                }
            }
            _ if self.rebuild_locked() => {}
            Act::Use(i) => {
                if self.use_bot(i) {
                    self.flat.bots = None;
                }
            }
            Act::Copy(i) => {
                let looks = self.looks();
                if let Some(s) = self.session.as_mut() {
                    s.copy_bot(i, looks);
                }
            }
            Act::Small(i) => {
                let (looks, small) = (self.looks(), self.small_bot());
                if let (Some(s), Some(b)) = (self.session.as_mut(), small) {
                    s.new_bot(i, b, looks);
                }
            }
            Act::Empty(i) if sure == Some(i) => {
                if let Some(s) = self.session.as_mut() {
                    s.empty_bot(i);
                }
            }
            Act::Empty(i) => {
                if let Some(b) = self.flat.bots.as_mut() {
                    b.sure = Some(i);
                }
            }
            Act::All | Act::Rest | Act::Cancel => {}
        }
    }

    fn answer_question(&mut self, a: Act) {
        let Some(s) = self.session.as_mut() else { return };
        match s.answer(a, self.world.haul_mut()) {
            Some(What::Stake(t)) => self.put_up(t),
            Some(What::Part { row, .. }) => self.sell_part(row, true),
            _ => {}
        }
        self.draft.shown = 0.0;
    }

    /// Keys while a sheet is up: a name is typed, Enter ends it, Esc goes back. Every key is taken.
    pub(crate) fn sheet_key(&mut self, code: winit::keyboard::KeyCode, text: Option<&str>) {
        use winit::keyboard::KeyCode as K;
        self.flat.layout = None;
        let asked = self.session.as_ref().is_some_and(|s| s.ask.is_some());
        if let Some((i, name)) = self.flat.bots.as_mut().filter(|_| !asked).and_then(|b| b.naming.as_mut()) {
            let i = *i;
            match code {
                K::Escape | K::Enter | K::NumpadEnter => self.sheet_act(Act::Name(i)),
                K::Backspace => _ = name.pop(),
                _ => *name = bots::tidy_name(&format!("{name}{}", text.unwrap_or_default())),
            }
        } else if code == K::Escape {
            self.sheet_act(if asked { Act::Cancel } else { Act::Close });
        }
    }

    fn sheet_now(&self) -> Option<Sheet> {
        let g = self.gl.as_ref()?;
        let (w, h, _) = hud::logical_size(g.size.0 as f32, g.size.1 as f32);
        self.sheet((w, h), self.garage_point())
    }

    /// Hand the sheet to the HUD. It belongs to the garage and to the cards before a tournament: anywhere else it is put away.
    pub(crate) fn show_sheet(&mut self) {
        if !self.in_garage() || self.weigh_open() {
            self.flat.bots = None;
            if let Some(s) = self.session.as_mut().filter(|s| !s.ask.as_ref().is_some_and(|a| matches!(a.what, What::Stake(_)))) {
                s.ask = None;
            }
        }
        let sheet = self.sheet_now();
        if let Some(g) = self.gl.as_ref() {
            g.scene.set_sheet(sheet);
        }
    }

    pub(crate) fn sheet_click(&mut self) {
        let at = self.garage_point();
        let inside = |r: [f32; 4]| at[0] >= r[0] && at[0] <= r[0] + r[2] && at[1] >= r[1] && at[1] <= r[1] + r[3];
        let hit = self.sheet_now().and_then(|s| s.hits.iter().find(|h| inside(h.0)).map(|h| h.1));
        if let Some(a) = hit {
            self.audio.sfx(pixbots_audio::sfx::Sfx::Click, 0.0, None);
            self.sheet_act(a);
        }
    }

    pub(crate) fn sheet_up(&self) -> bool {
        self.flat.bots.is_some() || self.session.as_ref().is_some_and(|s| s.ask.is_some())
    }

    /// Sell row `row` of the parts list. A part that other bots wear is asked about first (`agreed`: it has been).
    pub(crate) fn sell_part(&mut self, row: usize, agreed: bool) {
        let choice = match (self.flat.parts.as_ref(), self.session.as_ref()) {
            (Some(lib), Some(s)) => lib.iter().filter(|c| c.part.slot == s.tab).nth(row).cloned(),
            _ => None,
        };
        let Some(choice) = choice else { return };
        let parts = match &choice.shop {
            Some(buy) if !(buy.owned || self.market.owned_shop.contains(buy.id)) => return self.part_row_click(row), // the price is a button too
            Some(buy) => buy.parts.clone(),
            None if choice.found.is_some() => vec![choice.part.clone()],
            None => return,
        };
        let plain = resolve_build(Some("starter"));
        let (Some(s), Some(plain)) = (self.session.as_mut(), plain) else { return };
        if parts.iter().any(|p| s.editor.build.part(p.slot).is_some_and(|w| same_part(w, p) || w.same_as(p))) {
            s.message = Some(("you are wearing that part: fit another one first, then sell it".to_string(), 0.0));
            return;
        }
        let mut users: Vec<String> = parts.iter().flat_map(|p| s.worn_by(p)).collect();
        users.sort();
        users.dedup();
        if !users.is_empty() && !agreed {
            let what = What::Part { row, bots: users, name: choice.part.name.clone() };
            s.ask = Some(garage::ask::Ask { what, losses: Vec::new() });
            return;
        }
        let price = match (&choice.shop, &choice.found) {
            (Some(buy), _) => {
                self.market.owned_shop.remove(buy.id);
                save_owned(&self.market.owned_shop);
                buy.cost / 2
            }
            (None, Some(found)) => {
                let h = self.world.haul_mut();
                let Some(at) = h.parts.iter().position(|p| p == found) else { return };
                h.parts.remove(at);
                found.sell_value()
            }
            _ => return,
        };
        for p in &parts {
            s.part_sold(p, &plain);
        }
        self.paint.money = self.paint.money.saturating_add(price);
        save_paint(&self.paint);
        s.message = Some((format!("sold {} for {price} money ({} in the wallet)", choice.part.name, self.paint.money), 0.0));
        // the sale is saved with the run at once, so quitting cannot undo it
        if self.saves_runs() && self.cup.run.is_none() {
            let _ = self.save_run(true, Some(runsave::AUTO));
        }
        self.flat.parts = Some(self.library());
        self.flat.layout = None;
    }

    /// A tournament is over, or was skipped: the bot that was changed for it goes back on the bench.
    pub(crate) fn level_bot_back(&mut self) {
        if let Some(i) = self.cup.level_bot.take() {
            if self.use_bot(i) {
                let name = self.session.as_ref().map_or(String::new(), |s| s.bots.names[i].clone());
                self.hud.toasts.push((format!("{name} IS BACK"), 2, 0.0));
            }
        }
    }
}
