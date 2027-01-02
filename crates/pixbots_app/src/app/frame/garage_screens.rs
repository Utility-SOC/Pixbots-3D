//! The garage's screens, laid out and described for the cursor.

use crate::*;

/// How many rows of the parts list are on the screen at once.
pub(crate) const PARTS_SHOWN: usize = 11;

impl App {
    /// What the start button says.
    pub(super) fn start_label(&self, snap: Option<&pixbots_sim::Snapshot>) -> String {
        if self.cup.run.is_none() {
            let (have, cap) = self.cup.weight;
            if self.cup.weigh != WeighIn::No {
                return if have > cap { format!("TOO BIG: {have} OF {cap}") } else { format!("START THE TOURNAMENT ({have} OF {cap})") };
            }
            if self.cup.loan.is_some() {
                return "START THE TOURNAMENT (LOANED BOT)".to_string();
            }
        }
        // the next wave's house rule is told here too (the banner is hidden on this screen)
        let told = snap
            .map(|sn| {
                let mut parts: Vec<String> = Vec::new();
                if sn.game.next_rule != pixbots_sim::TableRule::Plain {
                    parts.push(sn.game.next_rule.name().to_string());
                }
                if sn.game.next_extraction {
                    parts.push("EXTRACTION".to_string());
                }
                parts
            })
            .filter(|p| !p.is_empty())
            .map(|p| format!("  ({})", p.join(", ")));
        match snap.map(|sn| (sn.game.phase, sn.game.wave)) {
            Some((pixbots_sim::Phase::Fighting, _)) => "BACK TO THE FIGHT".to_string(),
            Some((pixbots_sim::Phase::Cleared, wv)) => format!("START WAVE {}{}", wv + 1, told.unwrap_or_default()),
            Some((pixbots_sim::Phase::GameOver, _)) => "RESTART".to_string(),
            // ready: the next wave (wave 1 on a new run, a later one on a loaded run or --start-wave)
            Some((pixbots_sim::Phase::Ready, wv)) => format!("START WAVE {}", wv + 1),
            _ => "START WAVE 1".to_string(),
        }
    }

    /// The parts that fit the open slot: the title, the rows and the note, then what each sells for.
    pub(super) fn part_list(&self, s: &garage::Session) -> (Option<(String, Vec<String>, String)>, Vec<Option<String>>) {
        let mut parts_sell: Vec<Option<String>> = Vec::new();
        let parts = self.flat.parts.as_ref().map(|lib| {
            let fits: Vec<&PartChoice> = lib.iter().filter(|c| c.part.slot == s.tab).collect();
            let title = format!("PARTS FOR {}   WALLET {} MONEY", flat::slot_label(s.tab), self.paint.money);
            let first = self.flat.parts_first.min(fits.len().saturating_sub(PARTS_SHOWN));
            let rows: Vec<String> = fits.iter().skip(first).take(PARTS_SHOWN).map(|c| c.label.clone()).collect();
            let worn = s.editor.build.part(s.tab).cloned();
            // found parts sell by rarity; a bought shop part sells back for half what it cost (2026-11-28); never the one worn
            parts_sell = fits
                .iter()
                .skip(first)
                .take(PARTS_SHOWN)
                .map(|c| {
                    let wearing = worn.as_ref().is_some_and(|w| same_part(w, &c.part));
                    match (&c.found, &c.shop) {
                        (Some(d), _) => Some(if wearing { "WEARING IT".to_string() } else { format!("SELL {}", d.sell_value()) }),
                        (None, Some(b)) if b.owned || self.market.owned_shop.contains(b.id) => {
                            Some(if wearing { "WEARING IT".to_string() } else { format!("SELL BACK {}", b.cost / 2) })
                        }
                        (None, Some(b)) => Some(crate::app::parts_list::price_button(b.id, b.cost, self.paint.money, self.flat.buying.as_deref())),
                        _ => None,
                    }
                })
                .collect();
            let note = if fits.len() > PARTS_SHOWN {
                format!("{} TO {} OF {}: THE WHEEL SCROLLS", first + 1, first + PARTS_SHOWN, fits.len())
            } else if fits.is_empty() {
                "NO SAVED OR STOCK PART FITS THIS SLOT YET: SAVE A BUILD (S) TO ADD ITS PARTS".to_string()
            } else {
                "THE OLD PART'S LOOSE TILES GO BACK TO THE HAUL".to_string()
            };
            (title, rows, note)
        });
        (parts, parts_sell)
    }

    /// Lay the flat garage screen out for this window and cursor.
    pub(super) fn lay_out_flat_garage(&mut self, snap: Option<&pixbots_sim::Snapshot>) {
        // The flat garage screen: laid out for this window and cursor, the hex under the cursor described.
        self.flat.layout = None;
        if let (true, Some(g), Some(s)) = (self.flat.on && self.editing(), self.gl.as_ref(), self.session.as_ref()) {
            // laid out where the HUD draws it: in the scaled-down HUD space (hud::logical_size), the cursor too
            let (lw, lh, _) = hud::logical_size(g.size.0 as f32, g.size.1 as f32);
            let size = (lw, lh);
            let cursor = self.garage_point();
            let start = if self.bay.editing_slot.is_some() { "SAVE & BACK".to_string() } else { self.start_label(snap) };
            let weapon_list: Vec<(String, u8)> = Self::weapon_rows(s);
            let drag = match self.flat.drag {
                Some(FlatDrag::Row(_)) => s.selected(self.world.haul()).map(|t| t.tile_type.to_uppercase()),
                Some(FlatDrag::Hex(t)) => s.tile_at(t).map(|t| t.tile_type.to_uppercase()),
                Some(FlatDrag::Weapon(i)) => weapon_list.get(i).map(|w| w.0.clone()),
                Some(FlatDrag::Dial) => None,
                None => s.held_link.as_ref().map(|(_, _, t)| t.tile_type.to_uppercase()),
            };
            let (parts, parts_sell) = self.part_list(s);
            let groups = if self.flat.groups { Some(weapon_list.clone()) } else { None };
            let weapons = self.flat.weapons.map(|tab| {
                let dial = self.flat.dial.and_then(|t| {
                    let (idxs, title) = match t {
                        flat::DialTarget::Weapon(i) => (vec![i], weapon_list.get(i).map(|w| w.0.clone()).unwrap_or_default()),
                        flat::DialTarget::Group => (garage::group_members(s, tab), format!("GROUP {tab}")),
                    };
                    garage::dial_ui(s, &idxs, title)
                });
                flat::WeaponsUi { rows: Self::weapon_infos(s), tab, dial }
            });
            let ui = flat::Ui {
                popup: self.flat.popup,
                element_pick: self.flat.element_pick && self.flat.popup.is_some(),
                drag,
                codex: self.flat.codex,
                manual_page: self.flat.manual_page,
                parts,
                parts_sell,
                groups,
                weapons,
                drawer: self.flat.drawer,
                bots: self.size_label(),
                locked_below: (!self.feel[menu::ALL_BUTTONS] && self.school.lesson.is_none()).then(|| self.world.director().wave),
            };
            self.flat.layout = Some(flat::build(s, self.world.haul(), size, cursor, &start, &ui));
        }
    }

    /// Describe what the garage's crosshair is over, and feed the menu and the war room.
    pub(super) fn inspect_garage(&mut self, snap: Option<&pixbots_sim::Snapshot>, dt: Duration) {
        // Garage inspector: with the plates laid flat, whatever the crosshair is over is raised and described.
        self.flat.roll_pick = None;
        if let Some(g) = self.gl.as_ref() {
            // (the system's own pointer shows while the mouse is not captured: a crosshair under it would be a second cursor)
            g.scene.set_pointer_shown(g.window.is_some() && !self.input.captured);
        }
        if let (Some(g), Some(roll), Some(sn)) = (self.gl.as_ref(), self.flat.roll.as_ref(), snap) {
            let mut text = None;
            if self.flat.unroll >= 0.98 && self.story.cutscene.is_none() && !self.flat.on {
                let (eye, dir) =
                    (g.scene.eye(), g.scene.cursor_dir([g.size.0 as f32 * 0.5 + self.flat.cursor[0], g.size.1 as f32 * 0.5 + self.flat.cursor[1]], g.size));
                let p = sn.mechs[0].pos;
                self.flat.roll_pick = pixbots_build::pick_plate(roll, [eye.x - p[0], eye.y, eye.z - p[2]], [dir.x, dir.y, dir.z]);
                if let Some(info) = self.flat.roll_pick.and_then(|i| roll.cells[i].info.as_ref()) {
                    text = self.session.as_ref().and_then(|s| s.describe((info.slot, info.hex), self.world.haul())).or_else(|| Some(plate_text(info)));
                }
            }
            let flat = self.flat.unroll >= 0.98 && self.story.cutscene.is_none();
            if self.flat.on && flat {
                if let (Some(Some(flat::Hit::Hex(t))), Some(s)) = (self.flat.layout.as_ref().map(|l| l.at(self.garage_point())), self.session.as_ref()) {
                    text = s.describe(t, self.world.haul());
                }
            }
            g.scene.set_flat(self.flat.layout.as_ref().map(|l| l.flat.clone()));
            g.scene.set_run_label(self.hud.run_label.clone());
            let mut mv = self.menu.as_ref().map(|m| m.view(&self.input.bindings, self.input.sens)).or_else(|| self.newgame.as_ref().and_then(|n| n.view()));
            match mv.as_mut() {
                Some(v) => self.menu_anim.stamp(v, dt.as_secs_f32()),
                None => self.menu_anim.reset(),
            }
            g.scene.set_menu(mv);
            let names = self.enemy_names();
            g.scene.set_warroom(self.warroom.as_ref().filter(|w| w.open && flat).map(|w| w.hud(&names)));
            match self.session.as_ref() {
                Some(s) if flat => g.scene.set_garage_editor(s.tints(roll), Some(s.panel(self.world.haul()))),
                _ => g.scene.set_garage_editor(Vec::new(), None),
            }
            g.scene.set_inspector(
                text,
                if self.flat.unroll >= 0.98 && self.story.cutscene.is_none() {
                    Some([g.size.0 as f32 * 0.5 + self.flat.cursor[0], g.size.1 as f32 * 0.5 + self.flat.cursor[1]])
                } else {
                    None
                },
            );
        }
    }
}
