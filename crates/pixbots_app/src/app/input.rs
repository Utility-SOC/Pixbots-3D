//! The keyboard and the mouse: each event goes to whatever is in front (a menu, the garage, the carrier's bar) and last to the game.

use crate::*;

impl App {
    /// A screen that owns the keyboard while it is open takes the key; true when one did.
    pub(crate) fn screen_key(&mut self, el: &ActiveEventLoop, event: &winit::event::KeyEvent, code: winit::keyboard::KeyCode) -> bool {
        // F11 (or Alt+Enter style keyboards' F11): fullscreen on and off, anywhere, remembered for the next launch
        if code == winit::keyboard::KeyCode::F11 {
            if event.state == ElementState::Pressed && !event.repeat {
                self.toggle_fullscreen();
            }
            return true;
        }
        // the DIY builder, Kit Sculpting studio, and Paint Shop own the keyboard while open
        if self.studio.builder.is_some() {
            if event.state == ElementState::Pressed {
                self.builder_key(code);
            }
            return true;
        }
        if self.studio.sculptor.is_some() {
            if event.state == ElementState::Pressed {
                self.sculptor_key(code);
            }
            return true;
        }
        if self.studio.paint_shop_open {
            if event.state == ElementState::Pressed && !event.repeat {
                self.paint_shop_key(code);
            }
            return true;
        }
        if self.newgame_open() && self.menu.is_none() {
            if event.state == ElementState::Pressed && !event.repeat {
                let o = self.newgame.as_mut().map(|n| n.key(code)).unwrap_or(newgame::Outcome::Nothing);
                self.newgame_outcome(el, o);
            }
            return true; // the title and the pick own the keyboard while they are open
        }
        if self.photo.is_some() && self.menu.is_none() {
            if event.state == ElementState::Pressed && !event.repeat && self.photo.as_mut().map(|p| p.key(code)) == Some(photo::Key::Exit) {
                self.leave_photo();
            }
            return true; // photo mode owns the keyboard
        }
        if self.net.range.is_some() && self.menu.is_none() {
            if event.state == ElementState::Pressed && !event.repeat {
                self.range_key(code);
            }
            return true;
        }
        if self.sheet_up() && self.menu.is_none() && !self.in_ui_menu() {
            if event.state == ElementState::Pressed {
                self.sheet_key(code, event.text.as_deref());
            }
            return true;
        }
        if self.menu.is_some() {
            if event.state == ElementState::Pressed {
                let outcome = self.menu.as_mut().map(|m| m.key(code, &mut self.input.bindings, &mut self.input.sens)).unwrap_or(menu::Outcome::Nothing);
                self.handle_menu_outcome(outcome, el);
            }
            return true; // the menu owns the keyboard while it is open
        }
        false
    }

    /// The draft's cards take their keys before the garage does (its own number keys set a tile's faces); true when they did.
    fn draft_key(&mut self, event: &winit::event::KeyEvent, code: winit::keyboard::KeyCode) -> bool {
        let typing = self.session.as_ref().is_some_and(|s| s.typing);
        if event.state != ElementState::Pressed || event.repeat || typing || !self.in_garage() {
            return false; // (on the table they come through `action_pressed`)
        }
        self.input.bindings.action_for(code).is_some_and(|a| self.draft_action(a))
    }

    /// The garage and its war room take their keys; true when one did.
    pub(crate) fn garage_key(&mut self, event: &winit::event::KeyEvent, code: winit::keyboard::KeyCode) -> bool {
        if event.state == ElementState::Pressed
            && !event.repeat
            && code == winit::keyboard::KeyCode::KeyV
            && self.warroom.is_some()
            && self.flat.unroll >= 0.98
            && self.in_garage()
            && self.story.cutscene.is_none()
            && !self.warroom_open()
        {
            if let Some(w) = self.warroom.as_mut() {
                w.open = true;
            }
            return true;
        }
        if event.state == ElementState::Pressed && self.warroom_open() {
            let names = self.enemy_names();
            let ours = self.warroom.as_mut().is_some_and(|w| w.key(code, &names));
            if ours {
                return true;
            }
        }
        if event.state == ElementState::Pressed && self.editing() && self.session.as_ref().is_some_and(|s| s.typing) {
            // the haul search box has the keyboard: letters and digits go in, Backspace takes one out, Enter or Esc leaves it
            if let Some(s) = self.session.as_mut() {
                match code {
                    winit::keyboard::KeyCode::Escape | winit::keyboard::KeyCode::Enter => s.typing = false,
                    winit::keyboard::KeyCode::Backspace => {
                        let mut t = s.search.clone();
                        t.pop();
                        s.set_search(t);
                    }
                    _ => {
                        if let Some(txt) = event.text.as_ref() {
                            let add: String = txt.chars().filter(|c| c.is_alphanumeric() || *c == ' ').collect();
                            if !add.is_empty() && s.search.len() < 24 {
                                let t = format!("{}{}", s.search, add);
                                s.set_search(t);
                            }
                        }
                    }
                }
            }
            return true;
        }
        if event.state == ElementState::Pressed
            && !event.repeat
            && code == winit::keyboard::KeyCode::Escape
            && self.editing()
            && (self.flat.codex
                || self.flat.parts.is_some()
                || self.flat.groups
                || self.flat.weapons.is_some()
                || self.flat.popup.is_some()
                || self.flat.drawer.is_some())
        {
            self.flat.codex = false;
            self.flat.manual_page = 0;
            self.flat.parts = None;
            self.flat.groups = false;
            self.flat.weapons = None;
            self.flat.drawer = None;
            self.flat.popup = None;
            self.flat.element_pick = false;
            self.flat.layout = None;
            return true;
        }
        if self.bay.editing_slot.is_some()
            && event.state == ElementState::Pressed
            && !event.repeat
            && matches!(code, winit::keyboard::KeyCode::KeyB | winit::keyboard::KeyCode::Escape)
        {
            self.close_garage();
            return true;
        }
        if event.state == ElementState::Pressed && self.editing() {
            if let Some(ga) = garage::key_action(code) {
                if !event.repeat {
                    self.garage_do(ga);
                }
                return true; // the garage layer owns this key while the plates are flat
            }
        }
        false
    }

    /// The keys of a LAN lobby and its vote; true when it was one.
    pub(crate) fn lan_key(&mut self, code: winit::keyboard::KeyCode) -> bool {
        if let Some(l) = self.net.lan.as_mut() {
            if l.vote_pending.is_some() {
                match code {
                    winit::keyboard::KeyCode::KeyY => {
                        l.vote(true);
                        self.hud.toasts.push(("LAN: VOTED YES TO CONTINUE".to_string(), 2, 0.0));
                        return true;
                    }
                    winit::keyboard::KeyCode::KeyN => {
                        l.vote(false);
                        self.hud.toasts.push(("LAN: VOTED NO (LEAVING AFTER WAVE)".to_string(), 2, 0.0));
                        return true;
                    }
                    _ => {}
                }
            } else if !l.playing()
                && l.settings.as_ref().is_some_and(|s| s.game_type == pixbots_net::msg::GameType::Teams)
                && code == winit::keyboard::KeyCode::KeyT
            {
                let next = 1 - l.team;
                l.set_team(next);
                self.hud.toasts.push((format!("LAN: SWITCHED TO TEAM {}", if next == 0 { "A" } else { "B" }), 2, 0.0));
                return true;
            }
        }
        false
    }

    /// Tab in the carrier game: pilot the next unit, or select it when none is piloted.
    pub(crate) fn next_unit(&mut self) {
        if let Some(cur) = self.world.rts_pilot() {
            let mut units: Vec<(pixbots_sim::RtsPilot, &'static str)> = self
                .world
                .vehicles()
                .iter()
                .filter(|v| v.team == 0 && v.alive)
                .map(|v| {
                    let name = match v.kind {
                        pixbots_sim::vehicle::VehicleKind::Helicopter => "HELICOPTER",
                        pixbots_sim::vehicle::VehicleKind::Bomber => "FIGHTER-BOMBER",
                        pixbots_sim::vehicle::VehicleKind::Frigate => "CAPTURE FRIGATE",
                        pixbots_sim::vehicle::VehicleKind::Tank => "TANK",
                        pixbots_sim::vehicle::VehicleKind::Carrier => "CARRIER",
                        pixbots_sim::vehicle::VehicleKind::Destroyer => "DESTROYER",
                        pixbots_sim::vehicle::VehicleKind::Cruiser => "CRUISER",
                        pixbots_sim::vehicle::VehicleKind::Battleship => "BATTLESHIP",
                    };
                    (pixbots_sim::RtsPilot::Vehicle(v.id), name)
                })
                .collect();
            for (i, m) in self.world.mechs().iter().enumerate().skip(1) {
                if m.team == 0 && !m.dead {
                    units.push((pixbots_sim::RtsPilot::Mech(i), "SQUAD BOT"));
                }
            }
            if !units.is_empty() {
                let pos = units.iter().position(|(u, _)| *u == cur).map_or(0, |p| (p + 1) % units.len());
                let (next, label) = units[pos];
                self.world.pilot_unit(Some(next));
                self.hud.toasts.push((format!("PILOTING {label} (TAB NEXT, V EXIT)"), 2, 0.0));
            }
        } else {
            let friendly: Vec<usize> = self.world.vehicles().iter().enumerate().filter(|(_, v)| v.team == 0 && v.alive).map(|(i, _)| i).collect();
            if !friendly.is_empty() {
                let cur = self.command.selected.first().copied();
                let next = cur.and_then(|c| friendly.iter().position(|&i| i == c).map(|p| friendly[(p + 1) % friendly.len()])).unwrap_or(friendly[0]);
                self.command.selected = vec![next];
                self.hud.toasts.push(("CARRIER: SELECTED NEXT UNIT (V TO PILOT)".to_string(), 2, 0.0));
            }
        }
    }

    /// The carrier game's keys; true when it was one.
    pub(crate) fn carrier_key(&mut self, el: &ActiveEventLoop, event: &winit::event::KeyEvent, code: winit::keyboard::KeyCode) -> bool {
        let down = event.state == ElementState::Pressed;
        if self.bay.setup_open && self.bay.editing_slot.is_none() && down && !event.repeat {
            match code {
                winit::keyboard::KeyCode::Enter => {
                    self.apply_carrier_setup();
                    return true;
                }
                winit::keyboard::KeyCode::KeyB => {
                    let slot = self.bay.hover_slot.unwrap_or(self.bay.selected_slot).clamp(1, 4);
                    self.open_carrier_grid(slot);
                    return true;
                }
                winit::keyboard::KeyCode::ArrowLeft => {
                    self.bay.selected_slot = (self.bay.selected_slot + 4) % 5;
                    return true;
                }
                winit::keyboard::KeyCode::ArrowRight => {
                    self.bay.selected_slot = (self.bay.selected_slot + 1) % 5;
                    return true;
                }
                _ => {}
            }
            return true;
        }
        if down && !event.repeat && self.carrier_command(code) {
            return true;
        }
        if code == winit::keyboard::KeyCode::Tab && down && !event.repeat {
            self.next_unit();
            return true;
        }
        if self.carrier_command_cursor() {
            if down && !event.repeat && code == winit::keyboard::KeyCode::KeyX && self.bay.editing_slot.is_none() {
                self.world.clear_orders(&self.command.selected);
                self.world.clear_squad_orders(&self.command.squad_sel);
                return true;
            }
            if down && !event.repeat && self.bay.editing_slot.is_none() && self.carrier_order_key(code) {
                return true;
            }
        } else if self.is_piloting_carrier() && down && !event.repeat {
            // Control groups (1-9 / Ctrl+1-9) still work while at the Carrier's helm.
            use winit::keyboard::KeyCode as K;
            if matches!(code, K::Digit1 | K::Digit2 | K::Digit3 | K::Digit4 | K::Digit5 | K::Digit6 | K::Digit7 | K::Digit8 | K::Digit9)
                && self.carrier_order_key(code)
            {
                return true;
            }
        }
        if self.world.rts_pilot().is_none() {
            if down && !event.repeat && code == winit::keyboard::KeyCode::Enter && self.link.last_snap.as_ref().is_some_and(|s| s.game.match_won.is_some()) {
                self.relaunch("--carrier-duel", el);
                return true;
            }
            match code {
                winit::keyboard::KeyCode::ArrowUp => {
                    self.command.pan_keys[0] = down;
                    return true;
                }
                winit::keyboard::KeyCode::ArrowDown => {
                    self.command.pan_keys[1] = down;
                    return true;
                }
                winit::keyboard::KeyCode::ArrowLeft => {
                    self.command.pan_keys[2] = down;
                    return true;
                }
                winit::keyboard::KeyCode::ArrowRight => {
                    self.command.pan_keys[3] = down;
                    return true;
                }
                _ => {}
            }
        }
        false
    }

    /// Enter on a finished lesson: on to the next one.
    pub(crate) fn next_lesson(&mut self, el: &ActiveEventLoop) {
        if self.story.training {
            self.next_story_lesson();
            return;
        }
        // a finished standalone lesson: Enter goes on to the next one (or back to the list after the last)
        let next = self.school.lesson.as_ref().and_then(|l| self.school.course.next_after(&l.lesson.id)).map(|l| l.id.clone());
        match next {
            Some(id) => self.relaunch_with(&["--lesson", &id], el),
            None => self.relaunch("--training", el),
        }
    }

    /// The lesson of the first chapter that follows the one in play in a new game's first wave; none when the fight comes next.
    pub(crate) fn story_lesson_after(&self) -> Option<String> {
        self.school.lesson.as_ref().and_then(|l| self.school.course.opening(Some(&l.lesson.id))).map(|l| l.id.clone())
    }

    /// The lessons in a new game's first wave: the next one of the first chapter, or the fight (`training_frame` brings the enemy back).
    pub(crate) fn next_story_lesson(&mut self) {
        let next_ch1 = self.story_lesson_after();
        self.school.lesson_base = None;
        if let Some(id) = next_ch1 {
            self.school.lesson = training::Run::new(&self.school.course, &id);
        } else {
            self.story.training = false;
            self.school.lesson = None;
            self.hud.toasts.push(("STORY TRAINING COMPLETE — FIGHT ON!".to_string(), 3, 0.0));
        }
    }

    /// A bound key went down: the story, the garage, the weapons, Frank.
    pub(crate) fn action_pressed(&mut self, el: &ActiveEventLoop, action: Action) {
        match action {
            Action::Quit if self.story.cutscene.is_some() => {
                if let Some(cs) = self.story.cutscene.as_mut() {
                    cs.skip(); // Esc skips the scene instead of quitting
                }
            }
            Action::Confirm if self.school.lesson.as_ref().is_some_and(|l| l.done) && self.story.cutscene.is_none() => {
                self.input.held.set(action, false);
                self.next_lesson(el);
            }
            a if self.draft_action(a) => {}
            Action::Confirm if self.cup.run.is_some() && self.story.cutscene.is_none() => {
                self.tournament_confirm(); // Enter belongs to the board while a tournament runs
                self.input.held.set(action, false);
            }
            Action::Confirm if self.story.cutscene.is_none() && self.story_gate() => {
                self.input.held.set(action, false); // the press started a cinematic instead of the wave
            }
            Action::Confirm if self.garage && self.story.cutscene.is_none() => self.leave_garage_to_start(), // (the key stays held: the sim reads it)
            Action::Confirm | Action::Fire1 if self.story.cutscene.is_some() => {
                self.story.cutscene_click = true;
                self.input.held.set(action, false); // the click belongs to the scene, not the game
            }
            Action::Quit => {
                // Esc opens the pause menu; quitting is a row in it
                let mut m = menu::Menu::new();
                m.saves = save_list();
                m.volumes = self.volumes;
                m.feel = self.feel;
                m.saves = save_list();
                self.menu = Some(m);
                self.input.held = Default::default();
            }
            Action::ToggleStats => self.hud.show_stats = !self.hud.show_stats,
            Action::PhotoMode if self.story.cutscene.is_none() => {
                let yaw = self.link.last_snap.as_ref().and_then(|s| s.mechs.first()).map_or(0.0, |m| m.leg_yaw);
                self.photo = Some(photo::Photo::new(yaw, self.args.gfx.tilt));
                self.input.held = Default::default();
                println!("[photo] on: pictures go to {}", photo::photo_dir().map_or("(nowhere)".into(), |d| d.display().to_string()));
            }
            Action::TipJar => {
                if let Some(frank) = self.frank.tips.as_mut() {
                    frank.cooldown = 0.0;
                    if let Some(line) = frank.say("idle", self.time.run_time).or_else(|| frank.say("garage_return", self.time.run_time)) {
                        self.frank.note = Some((line.text, 0.0, line.topic));
                    }
                    frank.cooldown = 25.0;
                }
            }
            Action::Stamp => {
                if let (Some(frank), Some((_, _, Some(topic)))) = (self.frank.tips.as_mut(), self.frank.note.as_ref()) {
                    frank.silence(topic);
                    self.frank.note = Some(("Noted. I'll stop mentioning that one.".to_string(), FRANK_NOTE_SECONDS - 3.0, None));
                }
            }
            Action::Weapon1 => self.input.weapon_req = 1,
            Action::Weapon2 => self.input.weapon_req = 2,
            Action::Weapon3 => self.input.weapon_req = 3,
            Action::Weapon4 => self.input.weapon_req = 4,
            Action::ToggleGarage if self.cup.run.is_some() && !self.garage && tournament::bot_locked(self.args.rules.difficulty) => {
                self.hud.toasts.push(("YOUR BOT IS LOCKED FOR THE WHOLE TOURNAMENT".to_string(), 3, 0.0));
            }
            Action::ToggleGarage => {
                if self.garage {
                    if let Some(s) = self.session.as_mut() {
                        s.return_held_link();
                    }
                    self.garage = false;
                } else {
                    self.garage = true;
                    self.world.note_garage_visit();
                }
            }
            _ => self.switch_pressed(action),
        }
    }

    /// A bound key went down: the debug panel, the camera and the switches.
    pub(crate) fn switch_pressed(&mut self, action: Action) {
        match action {
            Action::DebugLoot => self.debug.open = !self.debug.open,
            Action::DebugUp if self.debug.open => {
                self.debug.sel.0 = (self.debug.sel.0 + pixbots_sim::loot::TILE_TYPES.len() - 1) % pixbots_sim::loot::TILE_TYPES.len()
            }
            Action::DebugDown if self.debug.open => self.debug.sel.0 = (self.debug.sel.0 + 1) % pixbots_sim::loot::TILE_TYPES.len(),
            Action::DebugLeft if self.debug.open => self.debug.sel.1 = self.debug.sel.1.saturating_sub(1),
            Action::DebugRight if self.debug.open => self.debug.sel.1 = (self.debug.sel.1 + 1).min(4),
            Action::DebugGrantTile if self.debug.open => {
                let t = pixbots_sim::loot::TILE_TYPES[self.debug.sel.0];
                self.debug.grants.push(pixbots_sim::LootDrop::Tile(pixbots_sim::LootTile::new(t, self.debug.sel.1)));
            }
            Action::DebugMakerPrev | Action::DebugMakerNext | Action::DebugSlotPrev | Action::DebugSlotNext if self.debug.open => {
                let forward = matches!(action, Action::DebugMakerNext | Action::DebugSlotNext);
                let (cur, n) = if matches!(action, Action::DebugMakerPrev | Action::DebugMakerNext) {
                    (&mut self.debug.part.0, pixbots_build::partgen::MAKER_NAMES.len())
                } else {
                    (&mut self.debug.part.1, DEBUG_SLOTS.len())
                };
                *cur = step_choice(*cur, n, forward);
            }
            Action::DebugGrantPart if self.debug.open => {
                let seed = self.world.tick_count().wrapping_mul(2654435761);
                self.debug.grants.push(pixbots_sim::LootDrop::Component(debug_component(seed, self.debug.sel.1, self.debug.part)));
            }
            Action::SensUp | Action::SensDown => {
                let f = if action == Action::SensUp { 1.25 } else { 0.8 };
                self.input.sens = (self.input.sens * f).clamp(menu::SENS_MIN, menu::SENS_MAX);
                println!("[input] torso sensitivity {:.2} mrad/px", self.input.sens);
                self.hud.toasts.push((format!("MOUSE SENSITIVITY {:.2}", self.input.sens), 0, 0.0));
            }
            Action::CameraNext => {
                // Choosing a camera view leaves the free camera and the garage view (they override the drive views).
                if self.camera.freecam || self.garage {
                    self.camera.freecam = false;
                    if let Some(s) = self.session.as_mut() {
                        s.return_held_link();
                    }
                    self.garage = false;
                } else {
                    self.camera.mode = self.camera.mode.next();
                }
                println!("[camera] {}", self.camera.mode.label());
            }
            Action::CycleOptics => {
                self.camera.optics = self.camera.optics.next();
                println!("[optics] {} zoom lens", self.camera.optics.label());
            }
            Action::MouseCapture => {
                self.input.want_capture = !self.input.want_capture;
                let on = self.input.want_capture;
                self.set_capture(on);
            }
            Action::FreeCursor => {
                self.input.cursor_mode = !self.input.cursor_mode;
                self.input.cursor = [0.0, 0.0];
                let (log, toast) = if self.input.cursor_mode {
                    (
                        "free cursor: the torso turns for as long as the cursor is off centre",
                        "FREE CURSOR ON: THE TORSO KEEPS TURNING WHILE THE CURSOR IS OFF CENTRE. SAME KEY FOR NORMAL AIM",
                    )
                } else {
                    ("aim point: the mouse moves a world-locked aim, the torso catches up", "FREE CURSOR OFF: NORMAL AIM")
                };
                println!("[aim] {log}");
                self.hud.toasts.push((toast.to_string(), 0, 0.0));
            }
            Action::ThrottleMode => {
                self.input.cruise = !self.input.cruise;
                println!("[throttle] {}", if self.input.cruise { "engine power: W/S set the speed, X = all stop" } else { "direct: hold W/S" });
            }
            Action::HudColor => {
                self.hud.theme = self.hud.theme.next();
                println!("[hud] colour {}", self.hud.theme.label());
            }
            Action::ToggleHud => {
                self.hud.on = !self.hud.on;
                println!("[hud] {}", if self.hud.on { "on" } else { "off" });
            }
            Action::TorsoLock => {
                self.input.torso_lock = !self.input.torso_lock;
                println!(
                    "[torso] {} (A/D {} , Q/E {})",
                    if self.input.torso_lock { "locked" } else { "free" },
                    if self.input.torso_lock { "turn" } else { "strafe" },
                    if self.input.torso_lock { "strafe" } else { "turn legs" }
                );
            }
            Action::FreeCam => {
                self.camera.freecam = !self.camera.freecam;
                self.camera.yaw = 0.0;
                println!("[camera] free camera {}", if self.camera.freecam { "on" } else { "off" });
            }
            Action::CycleBlockStyle => {
                self.wear.mesh_mode = match self.wear.mesh_mode {
                    pixbots_build::MeshMode::Fold => pixbots_build::MeshMode::Slab,
                    pixbots_build::MeshMode::Slab => pixbots_build::MeshMode::Fold,
                };
                self.wear.mode_dirty = true;
            }
            _ => {}
        }
    }

    /// A key went down or up: whatever is open gets it first, then the game's bindings.
    pub(crate) fn on_key(&mut self, el: &ActiveEventLoop, event: &winit::event::KeyEvent, code: winit::keyboard::KeyCode) {
        if self.screen_key(el, event, code) || self.draft_key(event, code) || self.garage_key(event, code) {
            return;
        }
        if event.state == ElementState::Pressed && !event.repeat && self.lan_key(code) {
            return;
        }
        if self.args.rules.carrier_mode && self.carrier_key(el, event, code) {
            return;
        }
        if event.state == ElementState::Pressed
            && !event.repeat
            && code == winit::keyboard::KeyCode::KeyI
            && self.story.training
            && self.school.lesson.is_some()
            && !self.in_garage()
        {
            self.story.training = false;
            self.school.lesson = None;
            self.school.lesson_base = None;
            self.hud.toasts.push(("TRAINING SKIPPED".to_string(), 2, 0.0));
            return;
        }
        // game modes: F5 to F8 pick a class and buy upgrades, comma and period buy what the mode sells (sent with the next command)
        if event.state == ElementState::Pressed && !event.repeat {
            use winit::keyboard::KeyCode as K;
            let bit = match code {
                K::F5 => pixbots_sim::command::BTN_SHOP_1,
                K::F6 => pixbots_sim::command::BTN_SHOP_2,
                K::F7 => pixbots_sim::command::BTN_SHOP_3,
                K::F8 => pixbots_sim::command::BTN_SHOP_4,
                K::Comma => pixbots_sim::command::BTN_SHOP_5,
                K::Period => pixbots_sim::command::BTN_SHOP_6,
                _ => 0,
            };
            if bit != 0 && (self.net.game_mode.is_some() || self.net.lan.as_ref().is_some_and(|l| l.playing())) {
                self.input.shop_keys |= bit;
            }
        }
        if event.state == ElementState::Pressed && !event.repeat && code == winit::keyboard::KeyCode::F10 && !self.in_garage() {
            self.school.controls_card_hidden = !self.school.controls_card_hidden;
            if !self.school.controls_card_hidden {
                self.school.controls_used = [false; 4];
            }
            return;
        }
        if let Some(action) = self.input.bindings.action_for(code) {
            let down = event.state == ElementState::Pressed;
            if !event.repeat {
                self.input.held.set(action, down);
                if down {
                    self.action_pressed(el, action);
                }
            }
        }
    }

    /// The pointer moved to `at`: the sculptor's orbit, the flat garage's cursor, the bay and the menu follow it.
    pub(crate) fn cursor_moved(&mut self, at: [f32; 2]) {
        let prev_px = self.input.mouse_px;
        self.input.mouse_px = at;
        if self.studio.orbiting {
            if let Some(sc) = self.studio.sculptor.as_mut() {
                sc.yaw -= (self.input.mouse_px[0] - prev_px[0]) * 0.008;
                sc.pitch = (sc.pitch + (self.input.mouse_px[1] - prev_px[1]) * 0.008).clamp(-0.6, 1.35);
            }
        }
        if let Some(v) = self.net.range.as_mut().filter(|v| v.live.turning) {
            v.live.look([at[0] - prev_px[0], at[1] - prev_px[1]]);
        }
        if !self.input.captured {
            if let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) {
                self.flat.cursor = [self.input.mouse_px[0] - w * 0.5, self.input.mouse_px[1] - h * 0.5];
            }
        }
        if self.bay.setup_open && self.bay.editing_slot.is_none() && !self.in_ui_menu() {
            if let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) {
                let s = hud::ui_scale(h);
                let (ux, uy) = (self.input.mouse_px[0] / s, self.input.mouse_px[1] / s);
                let (rects, _) = hud::carrier_setup_rects(w / s, h / s, 5);
                self.bay.hover_slot =
                    rects.iter().position(|r| ux >= r.card[0] && ux <= r.card[0] + r.card[2] && uy >= r.card[1] && uy <= r.card[1] + r.card[3]);
            }
        }
        if self.in_ui_menu() {
            if let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) {
                let s = hud::ui_scale(h);
                let mv = self.menu.as_ref().map(|m| m.view(&self.input.bindings, self.input.sens)).or_else(|| self.newgame.as_ref().and_then(|n| n.view()));
                if let Some((row, _)) = mv.and_then(|v| hud::Hud::menu_hit(w / s, h / s, &v, [self.input.mouse_px[0] / s, self.input.mouse_px[1] / s])) {
                    if let Some(m) = self.menu.as_mut() {
                        m.sel = row;
                    } else if let Some(n) = self.newgame.as_mut() {
                        n.sel = row;
                    }
                }
            }
        }
    }

    /// A click in a menu.
    pub(crate) fn menu_button(&mut self, el: &ActiveEventLoop, button: winit::event::MouseButton) {
        match button {
            winit::event::MouseButton::Left => {
                if let Some((w, h)) = self.gl.as_ref().map(|g| (g.size.0 as f32, g.size.1 as f32)) {
                    let s = hud::ui_scale(h);
                    let mv = self.menu.as_ref().map(|m| m.view(&self.input.bindings, self.input.sens)).or_else(|| self.newgame.as_ref().and_then(|n| n.view()));
                    if let Some((row, xf)) = mv.and_then(|v| hud::Hud::menu_hit(w / s, h / s, &v, [self.input.mouse_px[0] / s, self.input.mouse_px[1] / s])) {
                        if self.menu.is_some() {
                            let outcome =
                                self.menu.as_mut().map(|m| m.click(row, xf, &mut self.input.bindings, &mut self.input.sens)).unwrap_or(menu::Outcome::Nothing);
                            self.handle_menu_outcome(outcome, el);
                        } else if self.newgame_open() {
                            let outcome = self.newgame.as_mut().map(|n| n.click(row)).unwrap_or(newgame::Outcome::Nothing);
                            self.newgame_outcome(el, outcome);
                        }
                    }
                }
            }
            winit::event::MouseButton::Right => {
                if self.menu.is_some() {
                    let outcome = self
                        .menu
                        .as_mut()
                        .map(|m| m.key(winit::keyboard::KeyCode::Escape, &mut self.input.bindings, &mut self.input.sens))
                        .unwrap_or(menu::Outcome::Nothing);
                    self.handle_menu_outcome(outcome, el);
                } else if self.newgame_open() {
                    let outcome = self.newgame.as_mut().map(|n| n.back()).unwrap_or(newgame::Outcome::Nothing);
                    self.newgame_outcome(el, outcome);
                }
            }
            _ => {}
        }
    }

    /// The sculptor's brush goes down or up.
    pub(crate) fn sculpt_button(&mut self, state: ElementState) {
        let was_dragging = self.studio.dragging;
        self.studio.dragging = state == ElementState::Pressed;
        let (ctrl_down, shift_down) = (self.input.ctrl_down, self.input.shift_down);
        if self.studio.dragging && !was_dragging {
            if let (Some(sc), Some(g)) = (self.studio.sculptor.as_mut(), self.gl.as_ref()) {
                sc.begin_stroke();
                sc.stroke(self.input.mouse_px, g.size, ctrl_down, shift_down);
            }
        } else if !self.studio.dragging && was_dragging {
            if let Some(sc) = self.studio.sculptor.as_mut() {
                sc.end_stroke();
            }
        }
    }

    /// The right button: an order, a tile taken off, or the zoom lens.
    pub(crate) fn right_button(&mut self, state: ElementState) {
        if self.sheet_up() {
            return;
        }
        if let Some(v) = self.net.range.as_mut() {
            v.live.turning = state == ElementState::Pressed;
            return;
        }
        if state == ElementState::Pressed && self.bay.setup_open && self.bay.editing_slot.is_none() {
            self.carrier_setup_click(self.input.mouse_px[0], self.input.mouse_px[1]);
        } else if state == ElementState::Pressed && self.carrier_command_cursor() {
            if let Some(pos) = self.gl.as_ref().and_then(|g| g.scene.screen_to_ground(self.input.mouse_px, g.size)) {
                self.command.attack = false;
                self.command.patrol = false;
                self.carrier_right_click(pos);
            }
        } else if state == ElementState::Pressed && self.editing() {
            self.garage_do(garage::GarageAction::Remove);
        } else {
            self.camera.zoom_held = state == ElementState::Pressed;
        }
    }

    /// The left button: a pick, a drag, or the trigger.
    pub(crate) fn left_button(&mut self, state: ElementState) {
        if self.sheet_up() {
            if state == ElementState::Pressed {
                self.sheet_click();
            }
            return;
        }
        if self.net.range.is_some() {
            if state == ElementState::Pressed {
                self.range_click();
            }
            return;
        }
        if state == ElementState::Pressed && self.bay.setup_open && self.bay.editing_slot.is_none() {
            self.carrier_setup_click(self.input.mouse_px[0], self.input.mouse_px[1]);
        } else if state == ElementState::Pressed && self.carrier_command_cursor() {
            if self.carrier_bar_click() {
                return;
            }
            if self.command.attack {
                self.command.attack = false;
                if let Some(pos) = self.gl.as_ref().and_then(|g| g.scene.screen_to_ground(self.input.mouse_px, g.size)) {
                    self.carrier_order(pos, true);
                }
            } else if self.command.patrol {
                self.command.patrol = false;
                if let Some(pos) = self.gl.as_ref().and_then(|g| g.scene.screen_to_ground(self.input.mouse_px, g.size)) {
                    self.carrier_patrol(pos);
                }
            } else if !self.carrier_minimap_click() {
                self.command.press = Some(self.input.mouse_px);
            }
        } else if state == ElementState::Released && self.command.press.is_some() {
            self.carrier_select_release();
        } else if state == ElementState::Pressed && self.cards_open() && (self.draft_hover().is_some() || !self.in_garage()) {
            // a click on a card; beside them on the table it does nothing (the pointer is free there, so it must not fire)
            if let Some(k) = self.draft_hover() {
                self.card_pick((k < 3).then_some(k));
            }
        } else if state == ElementState::Pressed && self.editing() {
            self.flat_click();
        } else if state == ElementState::Released && self.flat.drag.is_some() {
            self.flat_release();
        } else {
            self.input.held.set(Action::Fire1, state == ElementState::Pressed);
        }
    }

    /// The wheel zooms or scrolls whatever is in front.
    pub(crate) fn wheel(&mut self, delta: winit::event::MouseScrollDelta) {
        let lines = match delta {
            winit::event::MouseScrollDelta::LineDelta(_, y) => y,
            winit::event::MouseScrollDelta::PixelDelta(p) => p.y as f32 / 40.0,
        };
        if self.net.range.is_some() {
            self.range_wheel(lines);
            return;
        }
        if let Some(b) = self.studio.builder.as_mut() {
            b.dist = (b.dist * (1.0 - lines * 0.1)).clamp(30.0, 600.0);
            return;
        }
        if let Some(sc) = self.studio.sculptor.as_mut() {
            if self.input.ctrl_down {
                sc.dist = (sc.dist * (1.0 - lines * 0.1)).clamp(14.0, 120.0);
            } else {
                sc.brush_radius = (sc.brush_radius + lines * 0.25).clamp(0.5, 6.0);
            }
            return;
        }
        if let Some(p) = self.photo.as_mut() {
            p.wheel(lines);
            return;
        }
        if self.sheet_up() {
            return;
        }
        if self.editing() && self.flat.on && self.flat.parts.is_some() {
            self.parts_wheel(lines);
            return;
        }
        if self.editing() {
            self.garage_do(if lines > 0.0 { garage::GarageAction::InvPrev } else { garage::GarageAction::InvNext });
            return;
        }
        if self.args.rules.carrier_mode && self.world.rts_pilot().is_none() && !self.editing() && self.bay.editing_slot.is_none() {
            self.command.zoom = (self.command.zoom * (1.0 - lines * 0.1)).clamp(160.0, 1800.0);
            return;
        }
        if self.zoomable() {
            self.camera.drive_zoom.wheel(lines);
            return;
        }
        self.camera.dist = (self.camera.dist * (1.0 - lines * 0.08)).clamp(25.0, 400.0);
    }
}
