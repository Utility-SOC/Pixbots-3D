//! The garage: clicks, drags, keys, and the build being edited.

use crate::*;

impl App {
    /// The editor takes the keys and clicks: only with --editor, only once the plates lie flat.
    pub(crate) fn editing(&self) -> bool {
        self.session.is_some()
            && self.flat.unroll >= 0.98
            && self.in_garage()
            && self.story.cutscene.is_none()
            && !self.warroom.as_ref().is_some_and(|w| w.open)
    }

    /// The War Room is open over the garage: it owns the keys.
    pub(crate) fn warroom_open(&self) -> bool {
        self.warroom.as_ref().is_some_and(|w| w.open) && self.flat.unroll >= 0.98 && self.in_garage() && self.story.cutscene.is_none()
    }

    /// The hex under the garage cursor, as (part, hex).
    fn garage_target(&self) -> Option<garage::Target> {
        if self.flat.on {
            return match self.flat.layout.as_ref().and_then(|l| l.at(self.garage_point())) {
                Some(flat::Hit::Hex(t)) => Some(t),
                _ => None,
            };
        }
        let roll = self.flat.roll.as_ref()?;
        let info = roll.cells.get(self.flat.roll_pick?)?.info.as_ref()?;
        Some((info.slot, info.hex))
    }

    /// The garage's K key (the part under the cursor) and L key (every part): the next body kit, saved for next time, the bot's meshes rebuilt. Every piece
    /// of every kit can be mixed with any other: hover the left arm, press K until it wears the kit you want, then hover the head and do the same.
    fn next_kit(&mut self, all: bool) {
        let tab = self.flat.on.then(|| self.session.as_ref().map(|s| s.tab)).flatten();
        let slot = if all { None } else { self.garage_target().map(|(slot, _)| slot).or(tab).map(|slot| slot as usize - 1) };
        self.step_kit(slot);
    }

    /// The paint shop's keys: P, O and I step the main, limbs and trim pots (buying a new pot on the way), Y wears the next whole livery.
    fn paint_do(&mut self, a: garage::GarageAction) {
        let r = match a {
            garage::GarageAction::Paint(z) => self.paint.cycle_zone(z),
            _ => self.paint.quick_paint(),
        };
        let text = match &r {
            Ok(m) | Err(m) => m.clone(),
        };
        if r.is_ok() {
            save_paint(&self.paint);
            for v in self.views.iter_mut().filter(|v| v.kind == 0) {
                v.dirty = true;
            }
        }
        println!("[paint] {text}  (money {})", self.paint.money);
        if let Some(s) = self.session.as_mut() {
            s.message = Some((text, 0.0));
        } else {
            self.frank.note = Some((text, 0.0, None));
        }
    }

    fn step_kit(&mut self, slot: Option<usize>) {
        match slot {
            // the whole bot: no kit, each maker's kit, then every champion kit you have won
            None => {
                let mut opts = vec![pixbots_build::kit::KitSet::default()];
                opts.extend(pixbots_build::kit::kits().iter().map(|k| pixbots_build::kit::KitSet::all(k.id)));
                opts.extend(champion_kits_owned());
                let at = opts.iter().position(|o| o.encode() == self.wear.kit_pick.encode());
                self.wear.kit_pick = opts[at.map_or(1, |i| (i + 1) % opts.len())];
            }
            // one part: a champion kit is won whole, so mixing parts goes back to the plain kits
            Some(_) => {
                if pixbots_build::kit_tier::league_of(self.wear.kit_pick.tier).is_some() {
                    self.wear.kit_pick.tier = 0;
                }
                self.wear.kit_pick.cycle(slot);
            }
        }
        save_kit(&self.wear.kit_pick);
        for v in self.views.iter_mut().filter(|v| v.kind == 0) {
            v.dirty = true;
        }
        let name = self.wear.kit_pick.describe();
        println!("[kit] {name}");
        if let Some(s) = self.session.as_mut() {
            s.message = Some((format!("body kit: {name}"), 0.0));
        } else {
            self.frank.note = Some((format!("Body kit: {name}"), 0.0, None));
        }
    }

    /// A left click in the garage: on the flat screen it picks a tab, a haul row or a button, starts the wave, or places on the hex under it;
    /// with the plates in the world it places on the plate under the crosshair.
    pub(crate) fn flat_click(&mut self) {
        if !self.flat.on {
            self.garage_do(garage::GarageAction::Place);
            return;
        }
        if let Some(g) = self.gl.as_ref() {
            if !self.input.captured {
                self.flat.cursor = [self.input.mouse_px[0] - g.size.0 as f32 * 0.5, self.input.mouse_px[1] - g.size.1 as f32 * 0.5];
            }
        } else {
            return;
        }
        let at = self.garage_point();
        let hit = self.flat.layout.as_ref().and_then(|l| l.at(at));
        if let Some(s) = self.session.as_mut() {
            s.typing = matches!(hit, Some(flat::Hit::Search));
        }
        // the popup's own buttons act on the tile it is open for
        let pop = self.flat.popup;
        let act = |this: &mut Self, a: garage::GarageAction| {
            if let (Some(t), Some(s)) = (pop, this.session.as_mut()) {
                s.apply(a, Some(t), this.world.haul_mut());
            }
        };
        let changes = matches!(
            hit,
            Some(
                flat::Hit::Face(_)
                    | flat::Hit::PopTurn
                    | flat::Hit::PickElement(_)
                    | flat::Hit::PickDecoySync(_)
                    | flat::Hit::PopLift
                    | flat::Hit::PopUpgrade
                    | flat::Hit::PopPromote
                    | flat::Hit::PartRow(_)
                    | flat::Hit::GroupMember(..)
            )
        );
        if changes && self.rebuild_locked() {
            return;
        }
        // a press anywhere but on an opener shuts the drop-up (stepping through the energy keeps it: the two buttons are pressed in turns)
        let keeps_open = matches!(
            hit,
            Some(flat::Hit::Drawer(_) | flat::Hit::PopPanel | flat::Hit::Button(garage::GarageAction::ScrubPrev | garage::GarageAction::ScrubNext))
        );
        if !keeps_open {
            self.flat.drawer = None;
        }
        match hit {
            Some(flat::Hit::Drawer(d)) => {
                self.audio.sfx(pixbots_audio::sfx::Sfx::Click, 0.0, None);
                self.flat.drawer = (self.flat.drawer != Some(d)).then_some(d);
                self.flat.popup = None;
                self.flat.element_pick = false;
                self.flat.layout = None;
            }
            Some(flat::Hit::Tab(slot)) => {
                if let Some(s) = self.session.as_mut() {
                    if s.held_link.is_some() {
                        s.message = Some(("place the link on the chassis first".to_string(), 0.0));
                        return;
                    }
                    self.flat.popup = None;
                    s.tab = slot;
                }
            }
            Some(flat::Hit::Row(i)) => {
                if let Some(s) = self.session.as_mut() {
                    if s.held_link.is_some() {
                        s.message = Some(("place the link on the chassis first".to_string(), 0.0));
                        return;
                    }
                    s.inv_sel = i;
                }
                self.flat.drag = Some(FlatDrag::Row(i));
            }
            Some(flat::Hit::Search) => {}
            Some(flat::Hit::Button(a)) => {
                self.audio.sfx(pixbots_audio::sfx::Sfx::Click, 0.0, None);
                self.garage_do(a)
            }
            Some(flat::Hit::Face(d)) => act(self, garage::GarageAction::Face(d)),
            Some(flat::Hit::PopTurn) => act(self, garage::GarageAction::Rotate),
            Some(flat::Hit::PopElement) => self.flat.element_pick = !self.flat.element_pick,
            Some(flat::Hit::PickElement(e)) => {
                if let (Some(t), Some(s)) = (pop, self.session.as_mut()) {
                    s.set_element(t, e);
                }
                self.flat.element_pick = false;
            }
            Some(flat::Hit::PickDecoySync(target)) => {
                if let (Some(t), Some(s)) = (pop, self.session.as_mut()) {
                    s.set_decoy_sync(t, target);
                }
                self.flat.element_pick = false;
            }
            Some(flat::Hit::PopLift) => {
                act(self, garage::GarageAction::Remove);
                self.flat.popup = None;
            }
            Some(flat::Hit::PopUpgrade) => act(self, garage::GarageAction::Upgrade),
            Some(flat::Hit::PopPromote) => act(self, garage::GarageAction::Promote),
            Some(flat::Hit::PopPanel) => {}
            Some(flat::Hit::PopClose) => {
                self.flat.popup = None;
                self.flat.element_pick = false;
            }
            Some(flat::Hit::PartRow(i)) => {
                let choice = match (self.flat.parts.as_ref(), self.session.as_ref()) {
                    (Some(lib), Some(s)) => lib.iter().filter(|c| c.part.slot == s.tab).nth(i).cloned(),
                    _ => None,
                };
                if let (Some(choice), Some(s)) = (choice, self.session.as_mut()) {
                    if let Some(buy) = choice.shop.clone() {
                        // the game shop: pay once (prize money), then it is yours to refit; an arm pack fits both arms
                        if !buy.owned && !self.market.owned_shop.contains(buy.id) {
                            if self.paint.money < buy.cost {
                                s.message = Some((format!("not enough money: {} costs {} and you have {}", choice.part.name, buy.cost, self.paint.money), 0.0));
                                self.flat.parts = None;
                                self.flat.layout = None;
                                return;
                            }
                            self.paint.money -= buy.cost;
                            save_paint(&self.paint);
                            self.market.owned_shop.insert(buy.id.to_string());
                            save_owned(&self.market.owned_shop);
                        }
                        for part in buy.parts {
                            s.use_part(part, self.world.haul_mut());
                        }
                        self.refresh_player_build();
                        self.flat.parts = None;
                        self.flat.layout = None;
                        return;
                    }
                    // a found component stays yours once fitted, like a bought one (2026-11-27, the user: it was used up on fitting, so swapping
                    // to another part and back lost it for good): it stays in the list to refit whenever
                    s.use_part(choice.part, self.world.haul_mut());
                    self.refresh_player_build();
                }
                self.flat.parts = None;
                self.flat.layout = None;
            }
            Some(flat::Hit::PartSell(i)) => {
                let choice = match (self.flat.parts.as_ref(), self.session.as_ref()) {
                    (Some(lib), Some(s)) => lib.iter().filter(|c| c.part.slot == s.tab).nth(i).cloned(),
                    _ => None,
                };
                // a bought shop part: back to the shop for half its price (not while any of its parts is worn)
                if let (Some(choice), Some(buy)) = (choice.as_ref(), choice.as_ref().and_then(|c| c.shop.clone())) {
                    let worn_any =
                        self.session.as_ref().is_some_and(|s| buy.parts.iter().any(|p| s.editor.build.part(p.slot).is_some_and(|w| same_part(w, p))));
                    if !(buy.owned || self.market.owned_shop.contains(buy.id)) {
                    } else if worn_any {
                        if let Some(s) = self.session.as_mut() {
                            s.message = Some(("you are wearing that part: fit another one first, then sell it back".to_string(), 0.0));
                        }
                    } else {
                        self.market.owned_shop.remove(buy.id);
                        save_owned(&self.market.owned_shop);
                        let price = buy.cost / 2;
                        self.paint.money = self.paint.money.saturating_add(price);
                        save_paint(&self.paint);
                        if let Some(s) = self.session.as_mut() {
                            s.message = Some((format!("sold {} back for {price} money ({} in the wallet)", choice.part.name, self.paint.money), 0.0));
                        }
                        self.flat.parts = Some(Self::read_library(self.world.haul(), &self.market.owned_shop));
                        self.flat.layout = None;
                    }
                } else if let (Some(choice), Some(found)) = (choice.as_ref(), choice.as_ref().and_then(|c| c.found.clone())) {
                    let worn = self.session.as_ref().and_then(|s| s.editor.build.part(choice.part.slot).cloned());
                    if worn.as_ref().is_some_and(|w| same_part(w, &choice.part)) {
                        if let Some(s) = self.session.as_mut() {
                            s.message = Some(("you are wearing that part: fit another one first, then sell it".to_string(), 0.0));
                        }
                    } else {
                        let h = self.world.haul_mut();
                        if let Some(at) = h.parts.iter().position(|p| *p == found) {
                            h.parts.remove(at);
                            let price = found.sell_value();
                            self.paint.money = self.paint.money.saturating_add(price);
                            save_paint(&self.paint);
                            // the sale is saved with the run at once, so quitting cannot undo it
                            if self.saves_runs() && self.cup.run.is_none() {
                                let _ = self.save_run(true, Some(runsave::AUTO));
                            }
                            if let Some(s) = self.session.as_mut() {
                                s.message = Some((format!("sold {} for {price} money ({} in the wallet)", choice.part.name, self.paint.money), 0.0));
                            }
                            self.flat.parts = Some(Self::read_library(self.world.haul(), &self.market.owned_shop));
                            self.flat.layout = None;
                        }
                    }
                }
            }
            Some(flat::Hit::GroupWeapon(i)) => self.flat.drag = Some(FlatDrag::Weapon(i)),
            Some(flat::Hit::GroupMember(g, i)) => {
                // a click on a weapon listed under a group takes it out of that group (it keeps at least one)
                if let (Some((slot, hex)), Some(s)) = (self.group_weapons().get(i).copied(), self.session.as_mut()) {
                    s.message = Some(match s.editor.toggle_group(slot, pixbots_build::HexCoord::new(hex.0, hex.1), g) {
                        Ok(_) => (format!("taken out of group {}", g + 1), 0.0),
                        Err(e) => (e.say().to_string(), 0.0),
                    });
                    self.refresh_player_build();
                }
                self.flat.layout = None;
            }
            Some(flat::Hit::GroupBox(_)) => {}
            Some(
                h @ (flat::Hit::WeaponPattern(..)
                | flat::Hit::WeaponAim(..)
                | flat::Hit::WeaponCharge(..)
                | flat::Hit::GroupCharge(_)
                | flat::Hit::WeaponGroup(..)
                | flat::Hit::WeaponTab(_)
                | flat::Hit::GroupPattern(_)
                | flat::Hit::GroupAim(_)),
            ) => self.weapons_click(h),
            Some(flat::Hit::WeaponDial(i)) => self.flat.dial = Some(flat::DialTarget::Weapon(i)),
            Some(flat::Hit::GroupDial) => self.flat.dial = Some(flat::DialTarget::Group),
            Some(flat::Hit::DialDrag) => {
                self.flat.drag = Some(FlatDrag::Dial);
                self.dial_apply(Some(true));
            }
            Some(flat::Hit::DialAuto) => self.dial_apply(Some(false)),
            Some(flat::Hit::DialStep(d)) => match (self.flat.dial, self.flat.weapons.unwrap_or(0)) {
                (Some(flat::DialTarget::Weapon(i)), _) => self.weapons_click(flat::Hit::WeaponAim(i, d)),
                (Some(flat::DialTarget::Group), _) => self.weapons_click(flat::Hit::GroupAim(d)),
                _ => {}
            },
            Some(flat::Hit::DialClose) => {
                self.flat.dial = None;
                self.flat.layout = None;
            }
            Some(flat::Hit::WeaponsClose) => {
                self.flat.weapons = None;
                self.flat.layout = None;
            }
            Some(flat::Hit::GroupsClose) => {
                self.flat.groups = false;
                self.flat.layout = None;
            }
            Some(flat::Hit::PartsClose) => {
                self.flat.parts = None;
                self.flat.layout = None;
            }
            Some(flat::Hit::ManualCopy(recipe)) => {
                self.copy_recipe(recipe);
                self.flat.codex = false;
                self.flat.manual_page = 0;
                self.flat.layout = None;
            }
            Some(flat::Hit::CodexClose) => {
                // a click turns the page; past the element codex it closes
                self.flat.manual_page += 1;
                if self.flat.manual_page > manual::count() {
                    self.flat.codex = false;
                    self.flat.manual_page = 0;
                    if let Some(tr) = self.telemetry.as_mut() {
                        tr.log_event(self.time.run_time, "manual_close", "");
                    }
                } else if let Some(tr) = self.telemetry.as_mut() {
                    tr.log_event(self.time.run_time, "manual_page", &format!("\"page\":{}", self.flat.manual_page));
                }
                self.flat.layout = None;
            }
            Some(flat::Hit::Deploy) => {
                if self.bay.editing_slot.is_some() {
                    self.close_garage();
                } else if self.cup.run.is_some() {
                    self.close_garage();
                    self.tournament_confirm();
                } else if self.link.last_snap.as_ref().is_some_and(|s| s.game.phase == pixbots_sim::Phase::Fighting) {
                    self.close_garage();
                } else if self.draft_action(Action::Confirm) {
                    // the cards are up: they are answered first
                } else if self.story.cutscene.is_none() && !self.story_gate() {
                    self.input.confirm_pulse.set(4);
                }
            }
            Some(flat::Hit::Hex(t)) => {
                let holding_link = self.session.as_ref().is_some_and(|s| s.held_link.is_some());
                let occupied = self.session.as_ref().is_some_and(|s| s.tile_at(t).is_some());
                if occupied && !holding_link {
                    // a press on a tile may start a drag; the release decides: on the same hex it opens the settings, on another it moves the tile
                    self.flat.drag = Some(FlatDrag::Hex(t));
                } else {
                    self.flat.popup = None;
                    self.garage_do(garage::GarageAction::Place);
                }
            }
            None => {
                self.flat.popup = None;
                self.flat.element_pick = false;
            }
        }
    }

    /// The left button went up: finish a drag. A haul row dropped on a hex places it; a tile dropped on another hex moves it; on its own hex it opens its settings.
    /// The weapon mounts of the bot, one row each: (label, fire groups).
    pub(crate) fn weapon_rows(s: &garage::Session) -> Vec<(String, u8)> {
        let mut out = Vec::new();
        for p in &s.editor.build.parts {
            let mut n = 0;
            for t in p.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")) {
                n += 1;
                let kind = if t.tile_type == "Missile Rack" { "MISSILES" } else { "MOUNT" };
                out.push((format!("{} {} {}", flat::slot_label(p.slot), kind, n), t.groups));
            }
        }
        out
    }

    /// The same list as `weapon_rows`, as the (part, hex) of each weapon.
    fn group_weapons(&self) -> Vec<(pixbots_build::BodySlot, (i32, i32))> {
        let Some(s) = self.session.as_ref() else { return Vec::new() };
        s.editor
            .build
            .parts
            .iter()
            .flat_map(|p| {
                p.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")).map(move |t| (p.slot, (t.coord.q, t.coord.r)))
            })
            .collect()
    }

    /// The weapons screen's rows, in the same order as `group_weapons`: what each mount is set to and what it would fire.
    pub(crate) fn weapon_infos(s: &garage::Session) -> Vec<flat::WeaponInfo> {
        let previews = pixbots_build::shots::previews(&s.editor.build, &s.flow);
        let mut out = Vec::new();
        for p in &s.editor.build.parts {
            let mut n = 0;
            for t in p.tiles.iter().filter(|t| matches!(t.tile_type.as_str(), "Weapon Mount" | "Missile Rack")) {
                n += 1;
                let rack = t.tile_type == "Missile Rack";
                let pv = previews.iter().find(|v| v.slot == p.slot && v.coord == (t.coord.q, t.coord.r));
                out.push(flat::WeaponInfo {
                    label: format!("{} {} {}", flat::slot_label(p.slot), if rack { "MISSILES" } else { "MOUNT" }, n),
                    info: pv.map_or("NO ENERGY: IT DOES NOT FIRE".to_string(), |v| format!("{:.0} DMG  {:.1} PER S", v.hits_for(), v.rate)),
                    pattern: (!rack).then_some(t.pattern),
                    mode: rack.then_some(t.mode),
                    charge: pixbots_build::shots::effective_charge(p, t),
                    charge_steps: pixbots_build::shots::charge_options(p, t).len() > 1,
                    degrees: pv.map(|v| v.angle_degrees()).or(t.heading.map(|h| ((h as i32 * 15 + 180).rem_euclid(360)) - 180)),
                    groups: t.groups,
                });
            }
        }
        out
    }

    /// Point the weapon(s) under the dial: `Some(true)` at the cursor (a press or a drag on the disc), `Some(false)` back to automatic.
    pub(crate) fn dial_apply(&mut self, at_cursor: Option<bool>) {
        let (Some(t), true) = (self.flat.dial, self.gl.is_some()) else { return };
        if self.rebuild_locked() {
            return;
        }
        let heading = if at_cursor == Some(true) {
            let Some(center) = self.flat.layout.as_ref().and_then(|l| l.flat.weapons.as_ref()).and_then(|w| w.dial.as_ref()).map(|d| d.center) else { return };
            let at = self.garage_point();
            Some(flat::dial_heading(center, at))
        } else {
            None
        };
        let tab = self.flat.weapons.unwrap_or(0);
        let Some(s) = self.session.as_mut() else { return };
        let idxs = match t {
            flat::DialTarget::Weapon(i) => vec![i],
            flat::DialTarget::Group => garage::group_members(s, tab),
        };
        if garage::set_headings(s, &idxs, heading) > 0 {
            self.refresh_player_build();
        }
    }

    /// A click on the weapons screen. `hit` is one of its own variants.
    fn weapons_click(&mut self, hit: flat::Hit) {
        if let flat::Hit::WeaponTab(t) = hit {
            self.flat.weapons = Some(t);
        } else if self.rebuild_locked() {
            return;
        } else if let Some(s) = self.session.as_mut() {
            let tab = self.flat.weapons.unwrap_or(0);
            if let Some(m) = garage::weapons_edit(s, tab, hit) {
                s.message = Some((m, 0.0));
            }
        }
        self.refresh_player_build();
        self.flat.layout = None;
    }

    pub(crate) fn flat_release(&mut self) {
        let Some(drag) = self.flat.drag.take() else { return };
        if let Some(g) = self.gl.as_ref() {
            if !self.input.captured {
                self.flat.cursor = [self.input.mouse_px[0] - g.size.0 as f32 * 0.5, self.input.mouse_px[1] - g.size.1 as f32 * 0.5];
            }
        } else {
            return;
        }
        let at = self.garage_point();
        let over = self.flat.layout.as_ref().and_then(|l| l.at(at));
        // a press and release on the same tile only opens its settings; everything else a drag does changes the build
        let looks = matches!((&drag, &over), (FlatDrag::Hex(a), Some(flat::Hit::Hex(b))) if a == b);
        if !looks && !over.is_none() && self.rebuild_locked() {
            return;
        }
        if let FlatDrag::Weapon(i) = drag {
            // a weapon dropped on a group box joins that group
            if let Some(flat::Hit::GroupBox(g)) = self.flat.layout.as_ref().and_then(|l| l.at(at)) {
                if let (Some((slot, hex)), Some(s)) = (self.group_weapons().get(i).copied(), self.session.as_mut()) {
                    let c = pixbots_build::HexCoord::new(hex.0, hex.1);
                    let already = s.editor.build.part(slot).and_then(|p| p.tiles.iter().find(|t| t.coord == c)).is_some_and(|t| t.groups >> g & 1 != 0);
                    s.message = Some(if already {
                        (format!("already in group {}", g + 1), 0.0)
                    } else {
                        match s.editor.toggle_group(slot, c, g) {
                            Ok(_) => (format!("added to group {}", g + 1), 0.0),
                            Err(e) => (e.say().to_string(), 0.0),
                        }
                    });
                    self.refresh_player_build();
                }
            }
            self.flat.layout = None;
            return;
        }
        let over = match self.flat.layout.as_ref().and_then(|l| l.at(at)) {
            Some(flat::Hit::Hex(t)) => Some(t),
            _ => None,
        };
        match (drag, over) {
            (FlatDrag::Weapon(_) | FlatDrag::Dial, _) => {}
            (FlatDrag::Row(_), Some(t)) => {
                if let Some(s) = self.session.as_mut() {
                    s.apply(garage::GarageAction::Place, Some(t), self.world.haul_mut());
                }
            }
            (FlatDrag::Hex(src), Some(dst)) if src == dst => self.flat.popup = Some(src),
            (FlatDrag::Hex(src), Some(dst)) => {
                self.flat.popup = None;
                if let Some(s) = self.session.as_mut() {
                    s.move_tile(src, dst, self.world.haul_mut());
                }
            }
            _ => {}
        }
    }

    /// Whether the bot cannot be changed now (a wave is on), telling the player so. Every way of changing the build asks this first: a rebuilt bot is a
    /// whole one, so a change mid-wave would be a free repair. (Between waves it is repaired anyway, and the countdown stands still under an open garage.)
    fn rebuild_locked(&mut self) -> bool {
        let locked = self.link.last_snap.as_ref().is_some_and(|s| s.game.phase == pixbots_sim::Phase::Fighting);
        if let (true, Some(s)) = (locked, self.session.as_mut()) {
            s.message = Some(("the bot cannot be rebuilt mid-wave".to_string(), 0.0));
        }
        locked
    }

    pub(crate) fn garage_do(&mut self, a: garage::GarageAction) {
        if !matches!(
            a,
            garage::GarageAction::Flow
                | garage::GarageAction::InvNext
                | garage::GarageAction::InvPrev
                | garage::GarageAction::TabNext
                | garage::GarageAction::TabPrev
                | garage::GarageAction::ToggleFlat
        ) && self.rebuild_locked()
        {
            return;
        }
        if matches!(a, garage::GarageAction::Kit | garage::GarageAction::KitAll) {
            self.next_kit(a == garage::GarageAction::KitAll);
            return;
        }
        if matches!(a, garage::GarageAction::Paint(_) | garage::GarageAction::QuickPaint) {
            self.paint_do(a);
            return;
        }
        if let Some(s) = self.session.as_mut() {
            if s.held_link.is_some()
                && matches!(a, garage::GarageAction::Parts | garage::GarageAction::Groups | garage::GarageAction::Weapons | garage::GarageAction::Diy)
            {
                s.message = Some(("place the link on the chassis first".to_string(), 0.0));
                return;
            }
        }
        if a == garage::GarageAction::Parts {
            self.flat.parts = if self.flat.parts.is_some() { None } else { Some(Self::read_library(self.world.haul(), &self.market.owned_shop)) };
            self.flat.layout = None;
            return;
        }
        if a == garage::GarageAction::Weapons {
            self.flat.weapons = if self.flat.weapons.is_some() { None } else { Some(0) };
            self.flat.groups = false;
            self.flat.layout = None;
            return;
        }
        if a == garage::GarageAction::Groups {
            self.flat.groups = !self.flat.groups;
            self.flat.weapons = None;
            self.flat.layout = None;
            return;
        }
        if a == garage::GarageAction::Diy {
            // the DIY builder on the part shown: from wave 100 (the expert kit), Legendary from 200, Mythic from 250
            let wave = self.world.director().wave;
            match (pixbots_build::diy::kit_for(wave), self.session.as_ref().map(|s| s.tab)) {
                (Some(cap), Some(slot)) => {
                    let existing = self.session.as_ref().and_then(|s| s.editor.build.part(slot).cloned());
                    self.studio.builder = builder::Builder::new(slot, existing.as_ref(), cap);
                }
                (None, _) => {
                    if let Some(s) = self.session.as_mut() {
                        s.message = Some(("build it yourself comes with the expert kit, at wave 100".to_string(), 0.0));
                    }
                }
                _ => {}
            }
            return;
        }
        if a == garage::GarageAction::Sculpt {
            if let (Some(b), Some(slot)) = (self.session.as_ref().map(|s| &s.editor.build), self.session.as_ref().map(|s| s.tab)) {
                let chassis = kitted(pixbots_build::Chassis::shaped(&self.args.bot.shape, self.args.bot.look), &self.wear.kit_pick).with_palette(self.livery());
                let parts = pixbots_build::build_meshes(b, &chassis, self.wear.mesh_mode);
                let verts = parts.into_iter().find(|p| p.slot == slot).map(|p| p.verts).unwrap_or_default();
                self.studio.sculptor = Some(sculpt::Sculptor::new(slot, verts, &self.studio.sculpts, chassis.style.palette));
            }
            return;
        }
        if a == garage::GarageAction::PaintShop {
            self.studio.paint_shop_open = true;
            return;
        }
        if a == garage::GarageAction::Codex {
            self.flat.codex = !self.flat.codex;
            self.flat.manual_page = 0;
            self.flat.layout = None;
            if let Some(tr) = self.telemetry.as_mut() {
                tr.log_event(self.time.run_time, if self.flat.codex { "manual_open" } else { "manual_close" }, "\"source\":\"button\"");
            }
            return;
        }
        if a == garage::GarageAction::TestRange {
            if let Some(b) = self.session.as_ref().map(|s| s.editor.build.clone()) {
                let chassis = pixbots_build::Chassis::shaped(&self.args.bot.shape, self.args.bot.look);
                let r = range::run(&b, &chassis, self.args.rules.packets, 10.0);
                if let Some(s) = self.session.as_mut() {
                    s.message = Some((r.say(), 0.0));
                }
            }
            return;
        }
        if a == garage::GarageAction::ToggleFlat {
            self.flat.on = !self.flat.on;
            self.flat.layout = None;
            if let Some(s) = self.session.as_mut() {
                s.message = Some((if self.flat.on { "flat garage screen" } else { "plates in the world" }.to_string(), 0.0));
            }
            return;
        }
        let mut target = self.garage_target();
        // on the flat screen the part tab stands in for "the part under the cursor" when the cursor is not over a hex (the action bar, a key press)
        if self.flat.on
            && target.is_none()
            && matches!(
                a,
                garage::GarageAction::AutoFill
                    | garage::GarageAction::Rebuild
                    | garage::GarageAction::ScrubNext
                    | garage::GarageAction::ScrubPrev
                    | garage::GarageAction::Drone
            )
        {
            target = self.session.as_ref().map(|s| (s.tab, (0, 0)));
        }
        if let Some(s) = self.session.as_mut() {
            let before_msg = s.message.clone();
            s.apply(a, target, self.world.haul_mut());
            if let Some(tr) = self.telemetry.as_mut() {
                match a {
                    garage::GarageAction::FixRouting => {
                        let changed = s.message != before_msg;
                        tr.log_event(self.time.run_time, "fix_routing", &format!("\"changed\":{changed}"));
                    }
                    garage::GarageAction::AutoFill => tr.log_event(self.time.run_time, "auto_fill", "\"scope\":\"part\""),
                    garage::GarageAction::AutoFillAll => tr.log_event(self.time.run_time, "auto_fill", "\"scope\":\"all\""),
                    garage::GarageAction::Flow => {
                        save_show_flow(s.show_flow);
                        tr.log_event(self.time.run_time, "energy_view", &format!("\"on\":{}", s.show_flow));
                    }
                    garage::GarageAction::Undo => tr.log_event(self.time.run_time, "undo", ""),
                    garage::GarageAction::Redo => tr.log_event(self.time.run_time, "redo", ""),
                    _ => {}
                }
            }
        }
    }

    /// Per frame: run the garage script once, push an edited build into the meshes and the sim body, save when asked.
    pub(crate) fn garage_editor_frame(&mut self, dt: f32) {
        if self.session.is_none() {
            return;
        }
        if self.link.last_snap.is_some() && !self.script.is_empty() {
            for step in std::mem::take(&mut self.script) {
                match step {
                    garage::Step::Grant(name, rarity, n) => {
                        for _ in 0..n {
                            self.world.debug_grant(pixbots_sim::LootDrop::Tile(pixbots_sim::LootTile::new(&name, rarity)));
                        }
                    }
                    garage::Step::Scrap(n) => self.world.haul_mut().scrap += n,
                    garage::Step::Select(name, rarity) => {
                        let ok = self.session.as_mut().is_some_and(|s| s.select(self.world.haul(), &name, rarity));
                        if !ok {
                            eprintln!("[garage] script: no {name} (rarity {rarity}) in the haul");
                        }
                    }
                    garage::Step::KitSlot(i) => self.step_kit(Some(i)),
                    garage::Step::Tab(slot) => {
                        if let Some(s) = self.session.as_mut() {
                            s.tab = slot;
                        }
                    }
                    garage::Step::Act(garage::GarageAction::Kit, _) => self.next_kit(true),
                    garage::Step::Act(garage::GarageAction::KitAll, _) => self.next_kit(true),
                    garage::Step::Act(a @ (garage::GarageAction::Paint(_) | garage::GarageAction::QuickPaint), _) => self.paint_do(a),
                    garage::Step::Act(a, t) => {
                        if let Some(s) = self.session.as_mut() {
                            s.apply(a, t, self.world.haul_mut());
                            if let Some((m, _)) = &s.message {
                                println!("[garage] {m}");
                            }
                        }
                    }
                    garage::Step::FlowOn(on) => {
                        if let Some(s) = self.session.as_mut() {
                            s.show_flow = on;
                        }
                    }
                }
            }
        }
        if !self.in_garage() && self.session.as_ref().is_some_and(|s| s.in_drone()) {
            // the garage closed with a drone's field open: put it back in its bay first
            let t = self.garage_target();
            if let Some(s) = self.session.as_mut() {
                s.apply(garage::GarageAction::Drone, t, self.world.haul_mut());
            }
        }
        let Some(s) = self.session.as_mut() else { return };
        s.tick(dt);
        // stuck: an unfed gun left on the grid for half a minute in the garage gets one pointer at the ways out
        if self.garage && !self.frank.stuck_told {
            self.frank.stuck_for = if s.breaks().is_empty() { 0.0 } else { self.frank.stuck_for + dt.min(0.1) };
            if self.frank.stuck_for > 30.0 {
                self.frank.stuck_told = true;
                self.hud.toasts.push(("STUCK? THE RED RING IS WHERE THE POWER STOPS. FIX ROUTING MENDS IT; THE FIELD MANUAL SHOWS WHY".to_string(), 3, 0.0));
            }
        }
        let (changed, save) = (std::mem::take(&mut s.changed), std::mem::take(&mut s.save_requested));
        // every frame, so the first edit has a baseline to compare with (a count is cheap)
        let n = s.editor.build.tile_count();
        let t = self.time.started.elapsed().as_secs_f32();
        if let Some(tr) = self.telemetry.as_mut() {
            tr.tiles_now(t, n);
        }
        // a vehicle's grid is not the bot: show it, but leave the bot and its saved build alone
        let vehicle = self.bay.editing_slot.is_some();
        if changed {
            if vehicle || self.session.as_ref().is_some_and(|s| s.in_drone()) {
                self.refresh_drone_view();
            } else {
                self.refresh_player_build();
            }
        }
        if save && !vehicle {
            self.save_player_build();
        }
    }

    /// A drone's field is open: show its plates in place of the bot's (the bot itself, and the sim, are untouched until it is closed).
    fn refresh_drone_view(&mut self) {
        let Some(b) = self.session.as_ref().map(|s| s.editor.build.clone()) else { return };
        self.build = Some(b);
        if let Some(v) = self.views.first_mut() {
            v.dead.clear();
            v.dirty = true;
        }
    }

    /// The edited build becomes the bot: meshes, mass and mobility, muzzles and hit cubes (the next wave start repairs the body anyway).
    pub(crate) fn refresh_player_build(&mut self) {
        let Some(b) = self.session.as_ref().map(|s| s.editor.build.clone()) else { return };
        let chassis = pixbots_build::Chassis::shaped(&self.args.bot.shape, self.args.bot.look);
        let mass = pixbots_build::bot_mass(&b, &chassis) as f32;
        let torso = b.part(pixbots_build::BodySlot::Torso);
        let cap = pixbots3d_core::torso_capacity(torso.map(|t| t.hexes.len()).unwrap_or(1), torso.map(|t| t.rarity).unwrap_or(0));
        let m = pixbots3d_core::mobility(mass, cap);
        self.world.set_mobility(0, pixbots_sim::Mobility { speed: m.speed, accel: m.accel, turn: m.turn });
        let mz = pixbots_build::muzzles(&b, &chassis);
        if !mz.is_empty() {
            self.world.set_muzzles(0, mz);
        }
        self.world.set_body(0, &pixbots_build::body_spec(&b, &chassis));
        self.world.set_resists(0, pixbots_build::guards::resists(&b, &pixbots_build::simulate_build(&b)));
        self.world.set_heal_beacon(pixbots_build::heal::beacon(&b, &pixbots_build::simulate_build(&b)).map(|p| (p.share, p.interval)));
        self.world.set_shield(pixbots_build::shield::pool_share(&b, &pixbots_build::simulate_build(&b)));
        self.world.set_magnet(pixbots_build::magnet::extra_reach(&b, &pixbots_build::simulate_build(&b)));
        {
            let f = pixbots_build::simulate_build(&b);
            let ck = pixbots_build::cloak::cloak(&b, &f);
            self.world.set_smoke(pixbots_build::smoke::smoke(&b, &f));
            self.world.set_gadgets(pixbots_build::gadgets::gadgets(&b, &f));
            self.world.set_utility(
                pixbots_build::utility::agility(&b, &f),
                pixbots_build::utility::anchor(&b, &f),
                pixbots_build::utility::reactive(&b),
                pixbots_build::utility::phase(&b, &f),
            );
            self.world.set_cloak(ck.map(|c| c.seconds));
            if let Some(c) = ck {
                self.world.set_cloak_power(c.recharge, c.detect);
                if !self.frank.cloak_tip_seen {
                    self.frank.cloak_tip_seen = true;
                    self.hud.toasts.push(("CLOAK FITTED: B TO VANISH, B AGAIN TO SHOW. FIRING BREAKS IT; YOUR FIRST SHOTS OUT HIT 2.5X".to_string(), 3, 0.0));
                }
            }
            self.world.set_jumpjets(0, Some(pixbots_build::jumpjet::spec(&b, &f)));
        }
        if let Some(k) = self.args.shots.fx_demo {
            self.world.set_fx_demo(k);
        }
        self.world.set_jammer(pixbots_build::jammer::jammer(&b, &pixbots_build::simulate_build(&b)).map(|j| (j.radius, j.strength)));
        if self.args.rules.packets {
            self.world.set_mounts(0, pixbots_build::shots::mount_specs(&b, &chassis, &pixbots_build::simulate_build(&b)));
        }
        if self.args.bot.drones.is_none() {
            self.world.set_drone_bays(&pixbots_build::bay::drone_specs(&b, &pixbots_build::simulate_build(&b)));
        }
        self.build = Some(b);
        if let Some(v) = self.views.first_mut() {
            v.dead.clear();
            v.dirty = true;
        }
    }

    /// The Field Manual's COPY THIS BUILD: put the recipe's torso and arms on the bot (in the maker's own shapes); what they replace goes back in the haul.
    fn copy_recipe(&mut self, recipe: usize) {
        if self.rebuild_locked() {
            return;
        }
        let Some(base) = resolve_build(Some("starter")) else { return };
        let Some(s) = self.session.as_mut() else { return };
        let bot = newgame::recipe_bot(&base, recipe, newgame::maker_of(&s.editor.build));
        use pixbots_build::BodySlot::{LeftArm, RightArm, Torso};
        for part in bot.parts.into_iter().filter(|p| matches!(p.slot, Torso | LeftArm | RightArm)) {
            s.use_part(part, self.world.haul_mut());
        }
        s.flow = s.editor.flow();
        s.message = Some((
            format!(
                "copied {} from the manual. Old tiles are in the haul; Z undoes a part at a time",
                ["the hunter", "the siege", "frost and flame"][recipe.min(2)]
            ),
            0.0,
        ));
        self.refresh_player_build();
        if let Some(tr) = self.telemetry.as_mut() {
            tr.log_event(self.time.run_time, "copy_build", &format!("\"recipe\":{recipe}"));
        }
        println!("[manual] copied recipe {recipe}");
    }

    /// Frank's garage welcome: one of his two scenes, by the run's seed.
    fn frank_garage_scene(&self) -> Option<pixbots_build::cutscene::Player> {
        let v = if self.args.run.seed.unwrap_or(1).is_multiple_of(2) { "a" } else { "b" };
        let path = format!("config/cutscenes/frank_garage_{v}.json");
        match pixbots_build::modfs::read_to_string(&path).map_err(|e| e.to_string()).and_then(|t| pixbots_build::cutscene::parse_scene(&t)) {
            Ok(scene) => Some(pixbots_build::cutscene::Player::new(scene).with_clips(load_clips())),
            Err(e) => {
                eprintln!("[frank] {path}: {e}");
                None
            }
        }
    }

    /// The first time this save's garage is on screen in a player's run (the story is on), Frank's welcome plays once (P1.5); a file in the
    /// data folder remembers it, so it never plays again.
    pub(crate) fn first_garage_welcome(&mut self) {
        // when his welcome has played out, the manual opens on its first page (he said he would)
        if self.flat.manual_after_welcome && self.story.cutscene.is_none() && self.in_garage() {
            self.flat.manual_after_welcome = false;
            self.flat.codex = true;
            self.flat.manual_page = 0;
            self.flat.layout = None;
            if let Some(tr) = self.telemetry.as_mut() {
                tr.log_event(self.time.run_time, "frank_scene_end", "");
                tr.log_event(self.time.run_time, "manual_open", "\"source\":\"auto\"");
            }
        }
        if self.frank.welcomed
            || self.story.book.is_none()
            || self.story.cutscene.is_some()
            || self.args.shots.shot.is_some()
            || self.cup.run.is_some()
            || !self.in_garage()
        {
            return;
        }
        self.frank.welcomed = true;
        if let Some(dir) = warroom::data_dir() {
            let _ = std::fs::create_dir_all(&dir);
            let _ = std::fs::write(dir.join(FRANK_WELCOME_FILE), "seen\n");
        }
        if let Some(p) = self.frank_garage_scene() {
            println!("[frank] the first garage: his welcome plays (once on this save)");
            self.story.cutscene = Some(p);
            self.flat.manual_after_welcome = true;
        }
    }

    /// A key in the DIY builder: turn the camera, mirror, fit the part (Enter) or put the builder away (Esc).
    pub(crate) fn builder_key(&mut self, code: winit::keyboard::KeyCode) {
        use winit::keyboard::KeyCode as K;
        let Some(b) = self.studio.builder.as_mut() else { return };
        match code {
            K::ArrowLeft | K::KeyA => b.yaw -= 0.15,
            K::ArrowRight | K::KeyD => b.yaw += 0.15,
            K::ArrowUp | K::KeyW => b.pitch = (b.pitch + 0.1).min(1.4),
            K::ArrowDown | K::KeyS => b.pitch = (b.pitch - 0.1).max(-1.2),
            K::KeyM => b.mirror = !b.mirror,
            K::Escape => {
                self.studio.builder = None;
                if let Some(g) = &self.gl {
                    g.scene.set_builder(None);
                }
            }
            K::Enter | K::NumpadEnter => self.builder_finish(),
            _ => {}
        }
    }

    /// Fit the built part to the bot: it replaces the part in its slot, whose tiles go to the haul, and the garage's grid takes it from here.
    pub(crate) fn builder_finish(&mut self) {
        let Some(b) = self.studio.builder.as_ref() else { return };
        let part = match b.finish() {
            Ok(p) => p,
            Err(e) => {
                if let Some(b) = self.studio.builder.as_mut() {
                    b.message = e.to_uppercase();
                }
                return;
            }
        };
        let (slot, rarity, n) = (part.slot, part.rarity, part.hexes.len());
        let saved_part = part.clone();
        let result = self.session.as_mut().map(|s| s.editor.replace_part(part));
        match result {
            Some(Ok(displaced)) => {
                for t in displaced {
                    self.world.haul_mut().give(pixbots_sim::LootTile::new(&t.tile_type, t.rarity));
                }
                Self::save_diy_part(&saved_part);
                self.studio.builder = None;
                if let Some(g) = &self.gl {
                    g.scene.set_builder(None);
                }
                self.refresh_player_build();
                if let Some(s) = self.session.as_mut() {
                    s.flow = s.editor.flow();
                    s.message = Some((
                        format!(
                            "your built {:?} is on: {n} hexes, {}. Its old tiles are in the haul",
                            slot,
                            pixbots_sim::loot::RARITY_NAMES[rarity.min(4) as usize].to_lowercase()
                        ),
                        0.0,
                    ));
                }
                println!("[diy] fitted a built {slot:?}: {n} blocks, rarity {rarity}");
            }
            Some(Err(e)) => {
                if let Some(b) = self.studio.builder.as_mut() {
                    b.message = e.say().to_uppercase();
                }
            }
            None => {}
        }
    }

    pub(crate) fn sculptor_key(&mut self, code: winit::keyboard::KeyCode) {
        use pixbots_build::sculpt::SculptShape as S;
        use winit::keyboard::KeyCode as K;
        let ctrl = self.input.ctrl_down;
        let shift = self.input.shift_down;
        let Some(sc) = self.studio.sculptor.as_mut() else { return };
        match code {
            K::KeyZ if ctrl => sc.undo(),
            K::KeyY if ctrl => sc.redo(),
            K::KeyD if shift => sc.duplicate_active(),
            K::Digit1 => sc.spawn(S::Cylinder),
            K::Digit2 => sc.spawn(S::Box),
            K::Digit3 => sc.spawn(S::Sphere),
            K::Digit4 => sc.spawn(S::Cone),
            K::Digit5 => sc.spawn(S::Wedge),
            K::KeyB => sc.cycle_brush(),
            K::KeyX => {
                sc.mirror_x = !sc.mirror_x;
                sc.message = format!("LIVE X-SYMMETRY: {}", if sc.mirror_x { "ON" } else { "OFF" });
            }
            K::KeyU => sc.subdivide_active(),
            K::KeyC => sc.cycle_color(),
            K::KeyF => sc.snap_to_plate(),
            K::KeyR => sc.cycle_scale_axis(),
            K::Comma => sc.adjust_strength(-0.05),
            K::Period => sc.adjust_strength(0.05),
            K::BracketLeft => sc.taper_active(-0.1, -0.1),
            K::BracketRight => sc.taper_active(0.1, 0.1),
            K::KeyW => sc.nudge_active(0.0, 0.0, -0.3),
            K::KeyS => sc.nudge_active(0.0, 0.0, 0.3),
            K::KeyA => sc.nudge_active(-0.3, 0.0, 0.0),
            K::KeyD => sc.nudge_active(0.3, 0.0, 0.0),
            K::ArrowUp => sc.nudge_active(0.0, 0.3, 0.0),
            K::ArrowDown => sc.nudge_active(0.0, -0.3, 0.0),
            K::ArrowLeft | K::KeyQ => {
                let axis = if shift {
                    0
                } else if ctrl {
                    2
                } else {
                    1
                };
                sc.rotate_active(axis, -0.2);
            }
            K::ArrowRight | K::KeyE => {
                let axis = if shift {
                    0
                } else if ctrl {
                    2
                } else {
                    1
                };
                sc.rotate_active(axis, 0.2);
            }
            K::Equal | K::NumpadAdd => sc.scale_active(1.1),
            K::Minus | K::NumpadSubtract => sc.scale_active(0.9),
            K::KeyM => sc.mirror_active(),
            K::Delete | K::Backspace => sc.delete_active(),
            K::Escape => {
                self.studio.sculptor = None;
                self.studio.dragging = false;
                self.studio.orbiting = false;
                if let Some(g) = &self.gl {
                    g.scene.set_sculpt(None);
                }
            }
            K::Enter | K::NumpadEnter => self.sculptor_finish(),
            _ => {}
        }
    }

    fn sculptor_finish(&mut self) {
        let Some(sc) = self.studio.sculptor.take() else { return };
        self.studio.dragging = false;
        self.studio.orbiting = false;
        self.studio.sculpts = sc.into_set();
        self.studio.sculpts.save_default();
        if let Some(g) = &self.gl {
            g.scene.set_sculpt(None);
        }
        for v in &mut self.views {
            if v.kind == 0 {
                v.dirty = true;
            }
        }
        if let Some(s) = self.session.as_mut() {
            s.message = Some(("kit sculpts saved and attached".to_string(), 0.0));
        }
    }

    pub(crate) fn paint_shop_key(&mut self, code: winit::keyboard::KeyCode) {
        use winit::keyboard::KeyCode as K;
        match code {
            K::Digit1 | K::KeyP => self.paint_do(garage::GarageAction::Paint(0)),
            K::Digit2 | K::KeyO => self.paint_do(garage::GarageAction::Paint(1)),
            K::Digit3 | K::KeyI => self.paint_do(garage::GarageAction::Paint(2)),
            K::KeyQ => self.paint_do(garage::GarageAction::QuickPaint),
            K::KeyK => self.garage_do(garage::GarageAction::Kit),
            K::KeyL => self.garage_do(garage::GarageAction::KitAll),
            K::Escape | K::Enter | K::NumpadEnter => {
                self.studio.paint_shop_open = false;
                if let Some(g) = &self.gl {
                    g.scene.set_paint_bench(None);
                }
            }
            _ => {}
        }
    }

    pub(crate) fn paint_shop_lines(&self) -> Vec<String> {
        vec![
            format!("PAINT SHOP   WALLET: {} MONEY   KIT: {}", self.paint.money, self.wear.kit_pick.encode().to_uppercase()),
            self.paint.describe().to_uppercase(),
            "1/P MAIN   2/O LIMBS   3/I TRIM   Q QUICK PAINT   K CYCLE KIT   L ALL KITS   ESC/ENTER BACK".to_string(),
        ]
    }

    /// Save a DIY-built part to the user's parts library so it stays selectable in the Parts browser (and unsellable, like saved parts).
    fn save_diy_part(part: &pixbots_build::model::Part) {
        let Some(dir) = pixbots_build::save::user_dir() else { return };
        let existing = pixbots_build::library::scan(&[dir.as_path()]);
        if existing.iter().any(|e| e.part == *part) {
            return;
        }
        let tag = format!("{:?}", part.slot).to_lowercase();
        let mut idx = 1u32;
        let path = loop {
            let candidate = dir.join(format!("diy_{tag}_{idx}.json"));
            if !candidate.exists() {
                break candidate;
            }
            idx += 1;
        };
        let build = pixbots_build::model::Build { name: part.name.clone(), parts: vec![part.clone()] };
        if let Err(e) = pixbots_build::save::save_build(&build, &path) {
            eprintln!("[diy] could not save part to {}: {e}", path.display());
        }
    }

    /// Close the garage, returning any chassis link held in hand back to its original hex first.
    pub(crate) fn close_garage(&mut self) {
        self.flat.drawer = None;
        if let Some(slot) = self.bay.editing_slot.take() {
            if let Some(s) = self.session.as_ref() {
                if let Some(mut part) = s.editor.build.parts.first().cloned() {
                    pixbots_build::vehicle_bay::sanitize_loadout(&mut part);
                    if let Some(vs) = self.bay.cfg.vehicle_slot_mut(slot) {
                        vs.loadout = part;
                    }
                    self.hud.toasts.push(("VEHICLE HEX GRID SAVED (NO NUCLEAR/VORTEX)".to_string(), 2, 0.0));
                }
            }
            self.session = self.bay.stash.take();
            self.flat.popup = None;
            self.flat.drawer = None;
            self.refresh_player_build();
            self.garage = false;
            return;
        }
        let returned = self.session.as_mut().is_some_and(|s| {
            let had = s.held_link.is_some();
            s.return_held_link();
            had
        });
        if returned {
            self.refresh_player_build();
        }
        self.garage = false;
    }

    /// Every part of the player's saved builds and the game's stock builds, for the parts browser.
    pub(crate) fn read_library(haul: &pixbots_sim::Haul, owned: &std::collections::HashSet<String>) -> Vec<PartChoice> {
        // components found in the field come first: each is generated now, its hex pattern shaped by the maker that built it
        let mut out: Vec<PartChoice> = haul
            .parts
            .iter()
            .filter_map(|d| {
                let slot = pixbots_build::partgen::slot_of_drop(d.slot)?;
                let part = pixbots_build::kitted::part_for(slot, d.rarity, d.maker(), d.seed, d.kit)?;
                let label = format!(
                    "FOUND  {} {}   {} HEXES  {}",
                    ["COMMON", "UNCOMMON", "RARE", "LEGENDARY", "MYTHIC"][d.rarity.min(4) as usize],
                    part.name.to_uppercase(),
                    part.hexes.len(),
                    d.prefix.to_uppercase()
                );
                Some(PartChoice { part, label, found: Some(d.clone()), shop: None })
            })
            .collect();
        // the game shop's components: one row for each slot an item fits (an arm pack shows on both arms and fits both when bought)
        for item in pixbots_build::catalog::all() {
            let have = owned.contains(item.id);
            let tag = match item.kind {
                pixbots_build::catalog::Kind::Backpack => "BACKPACK",
                pixbots_build::catalog::Kind::ArmPack => "ARM PACK",
                pixbots_build::catalog::Kind::Arm => "ARM",
            };
            let price = if have { "OWNED".to_string() } else { format!("{}  {} MONEY", item.price().trim_start_matches('$'), item.cost()) };
            for part in &item.parts {
                let label = format!("SHOP {tag}  {}  {}  {}", item.name.to_uppercase(), price, pixbots_build::catalog::tagline(item.id));
                out.push(PartChoice {
                    part: part.clone(),
                    label,
                    found: None,
                    shop: Some(ShopBuy { id: item.id, cost: item.cost(), parts: item.parts.clone(), owned: have }),
                });
            }
        }
        let mine = pixbots_build::save::user_dir();
        let stock = std::path::Path::new("config/builds");
        let mut dirs: Vec<&std::path::Path> = Vec::new();
        if let Some(m) = mine.as_deref() {
            dirs.push(m);
        }
        dirs.push(stock);
        let mod_dirs: Vec<std::path::PathBuf> = pixbots_build::modfs::loaded().iter().map(|m| m.dir.join("config/builds")).collect();
        dirs.extend(mod_dirs.iter().map(|d| d.as_path()));
        out.extend(pixbots_build::library::scan(&dirs).into_iter().map(|e| PartChoice { label: e.label(), part: e.part, found: None, shop: None }));
        out
    }

    fn save_player_build(&mut self) {
        let Some(s) = self.session.as_mut() else { return };
        // saved under the name it was launched with, so `--build NAME` finds the edited copy next time
        let launched = self
            .args
            .bot
            .build
            .as_deref()
            .filter(|b| !pixbots_build::share::looks_like_code(b))
            .map(|b| std::path::Path::new(b).file_stem().and_then(|x| x.to_str()).unwrap_or(b).to_string())
            .unwrap_or_else(|| "testbed".to_string());
        let name: String = launched.chars().map(|c| if c.is_ascii_alphanumeric() || c == '-' || c == '_' { c } else { '_' }).collect();
        let name = if name.is_empty() { "build".to_string() } else { name };
        let Some(dir) = pixbots_build::save::user_dir() else {
            s.message = Some(("cannot find a home folder to save in".to_string(), 0.0));
            return;
        };
        let path = dir.join(format!("{name}.json"));
        match pixbots_build::save::save_build(&s.editor.build, &path) {
            Ok(()) => {
                s.unsaved = false;
                println!("[garage] saved {}", path.display());
                // the share code beside it: paste it to a friend, start with --build PXB1-... (or --build name.code.txt)
                let code = pixbots_build::share::encode(&s.editor.build);
                let _ = std::fs::write(dir.join(format!("{name}.code.txt")), &code);
                // one code per part, a line each ("slot name code"): any of them can be grafted into another bot with --graft
                let parts: String =
                    s.editor.build.parts.iter().map(|p| format!("{:?}\t{}\t{}\n", p.slot, p.name, pixbots_build::share::encode_part(p))).collect();
                let _ = std::fs::write(dir.join(format!("{name}.parts.txt")), parts);
                println!("[share] {code}");
                s.message = Some((format!("saved {name}"), 0.0));
            }
            Err(e) => {
                eprintln!("[garage] {e}");
                s.message = Some(("could not save (see the console)".to_string(), 0.0));
            }
        }
    }

    /// The garage view is shown in the pauses between waves (and by Tab).
    pub(crate) fn in_garage(&self) -> bool {
        // a LAN match has no waves and no garage: the world is shared, nobody rebuilds mid-match
        if self.net.game_mode.is_some() || self.net.lan.as_ref().is_some_and(|l| l.playing()) {
            return false;
        }
        if self.args.rules.carrier_mode {
            return self.garage;
        }
        // (while the title or the first-bot pick is up the table is just the stage behind it: no garage, no HUD)
        // (a wave cleared in continuous mode is a breather on the table, not the garage)
        !self.newgame_open()
            && (self.garage
                || (self.game_enabled
                    && self.cup.run.is_none()
                    && self.link.last_snap.as_ref().map(|s| s.game.phase != pixbots_sim::Phase::Fighting && s.game.auto_next.is_none()).unwrap_or(true)))
    }

    /// Keep one GPU mesh per bot in the snapshot: add new bots, reset when a bot is rebuilt or repaired, and rebuild any mesh whose cubes
    /// were destroyed since the last frame (destroyed cubes vanish and expose the ones behind).
    /// The shop window's look for the current story wave (act one's pale day when the story is off).
    /// The stock level of each maker's bay of shelves at the current wave, or None when the bays are off (`--no-shelves`, or a room that is not the shop).
    pub(crate) fn shop_levels(&self) -> Option<[f32; 8]> {
        if !self.args.rules.shelves || !matches!(self.look().1, scenery::Room::Shop | scenery::Room::Rails | scenery::Room::Corner) {
            return None;
        }
        let wave = self.args.bot.stock_wave.or_else(|| self.link.last_snap.as_ref().map(|s| s.game.wave)).unwrap_or(1).max(1);
        Some(self.market.stock.levels(wave))
    }

    /// The garage cursor in the HUD's (scaled) space: where the flat garage screen is laid out and hit-tested.
    pub(crate) fn garage_point(&self) -> [f32; 2] {
        let Some(g) = self.gl.as_ref() else { return [0.0, 0.0] };
        let (w, h) = (g.size.0 as f32, g.size.1 as f32);
        let s = hud::ui_scale(h);
        [(w * 0.5 + self.flat.cursor[0]) / s, (h * 0.5 + self.flat.cursor[1]) / s]
    }

    /// The garage's mouse and A / D, read every frame (not every tick: the game is paused while the garage is open, 2026-11-27). `frames` is
    /// this frame's length in 60ths of a second, so the turns keep the speed they had when they ran per tick.
    pub(crate) fn garage_input(&mut self, frames: f32) {
        if self.flat.unroll >= 0.98 && self.story.cutscene.is_none() {
            // plates laid flat: the mouse is a cursor over them, and A / D swing the camera round
            if self.input.captured {
                let (hw, hh) = self.gl.as_ref().map_or((600.0, 340.0), |g| (g.size.0 as f32 * 0.5, g.size.1 as f32 * 0.5));
                self.flat.cursor[0] = (self.flat.cursor[0] + self.input.mouse_dx).clamp(-hw, hw);
                self.flat.cursor[1] = (self.flat.cursor[1] + self.input.mouse_dy).clamp(-hh, hh);
            }
            self.camera.orbit +=
                (self.input.held.axis(Action::StrafeLeft, Action::StrafeRight) as f32 / 127.0 * 0.02 + if self.flat.on { 0.003 } else { 0.0 }) * frames;
        } else {
            self.camera.orbit += self.input.mouse_dx * 0.005 + 0.004 * frames; // slow auto-turn so every side of the bot shows
        }
        self.input.mouse_dx = 0.0;
        self.input.mouse_dy = 0.0;
    }
}
