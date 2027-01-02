//! Menus, the new-game screens, the pad, and which screen has the pointer.

use crate::*;

impl App {
    /// The gamepad, once a frame: what it holds is held (and let go when it lets go), its right stick moves the aim like the mouse, Back
    /// switches the garage.
    pub(crate) fn pad_frame(&mut self) {
        if self.args.gfx.headless_gl {
            return; // like the mouse (`device_event`): a pad on the desk must not play a run with no window
        }
        let f = self.input.pad.poll();
        for a in self.input.pad_held.iter().filter(|a| !f.held.contains(a)) {
            self.input.held.set(*a, false);
        }
        for a in &f.held {
            self.input.held.set(*a, true);
        }
        if self.cards_open() {
            // the pad has no number keys: while the cards are up its d-pad chooses
            for (a, k) in [(Action::TurnLegsLeft, Some(0)), (Action::NextPower, Some(1)), (Action::TurnLegsRight, Some(2)), (Action::DroneOrders, None)] {
                if f.held.contains(&a) && !self.input.pad_held.contains(&a) {
                    self.card_pick(k);
                }
            }
            if f.held.contains(&Action::Confirm) && !self.input.pad_held.contains(&Action::Confirm) {
                self.hud.toasts.push(("CHOOSE FIRST: D-PAD LEFT, UP OR RIGHT, DOWN TAKES NONE".to_string(), 1, 0.0));
            }
        }
        if f.held.contains(&Action::Confirm) && !self.input.pad_held.contains(&Action::Confirm) && !self.cards_open() && self.story.cutscene.is_none() {
            self.leave_garage_to_start();
        }
        self.input.pad_held = f.held;
        if f.look != (0.0, 0.0) {
            self.input.mouse_dx += f.look.0;
            self.input.mouse_dy += f.look.1;
            if self.input.cursor_mode && !self.camera.freecam && !self.in_garage() {
                if let Some(g) = &self.gl {
                    let (hx, hy) = (g.size.0 as f32 * 0.42, g.size.1 as f32 * 0.38);
                    self.input.cursor[0] = (self.input.cursor[0] + f.look.0).clamp(-hx, hx);
                    self.input.cursor[1] = (self.input.cursor[1] + f.look.1).clamp(-hy, hy);
                }
            }
        }
        if f.garage && self.story.cutscene.is_none() && self.cup.run.is_none() {
            if self.garage {
                self.close_garage();
            } else {
                self.garage = true;
                self.world.note_garage_visit();
            }
        }
    }

    /// Is the title or the first-bot pick on screen (not Frank's welcome, which is a cutscene)?
    pub(crate) fn newgame_open(&self) -> bool {
        self.newgame.as_ref().is_some_and(|n| n.stage != newgame::Stage::Intro)
    }

    pub(crate) fn in_ui_menu(&self) -> bool {
        self.menu.is_some() || self.newgame_open()
    }

    /// True whenever the player needs a free OS cursor (menus, flat garage, cutscenes, sculpting, paint shop, carrier command).
    pub(crate) fn needs_free_cursor(&self) -> bool {
        self.in_ui_menu()
            || (self.in_garage() && self.flat.on)
            || self.net.range.is_some()
            || self.cards_open()
            || self.sheet_up()
            || self.story.cutscene.is_some()
            || self.studio.builder.is_some()
            || self.studio.sculptor.is_some()
            || self.studio.paint_shop_open
            || self.bay.setup_open
            || self.carrier_command_cursor()
    }

    /// A screen that needed the pointer has closed (the garage, a menu, a scene) and the mouse is still loose. Only a click used to take it
    /// back, so a player who fires with a key aimed a whole fight with the pointer wandering over it (the user, 2026-12-30).
    pub(crate) fn wants_the_mouse_back(&self) -> bool {
        let playing = self.args.shots.shot.is_none() && self.args.bench.seconds.is_none();
        let focused = self.gl.as_ref().and_then(|g| g.window.as_ref()).is_some_and(|w| w.has_focus());
        let since_last_try = self.input.captured_at.map(|t| t.elapsed().as_secs_f32());
        playing && !self.needs_free_cursor() && aim::take_mouse(self.input.want_capture, self.input.captured, focused, since_last_try)
    }

    pub(crate) fn handle_menu_outcome(&mut self, outcome: menu::Outcome, el: &ActiveEventLoop) {
        match outcome {
            menu::Outcome::Resume => {
                self.menu = None;
                save_keys(&self.input.bindings, self.input.sens);
            }
            menu::Outcome::MainMenu => {
                save_keys(&self.input.bindings, self.input.sens);
                self.relaunch("--new-game", el);
            }
            menu::Outcome::Quit if self.school.lesson.is_some() => {
                save_keys(&self.input.bindings, self.input.sens);
                self.relaunch("--training", el);
            }
            menu::Outcome::Quit => {
                save_keys(&self.input.bindings, self.input.sens);
                self.finish(el);
            }
            menu::Outcome::Save => {
                let cleared = self.link.last_snap.as_ref().is_some_and(|sn| sn.game.phase != pixbots_sim::Phase::Fighting);
                let msg = if !self.saves_runs() {
                    "THIS KIND OF RUN IS NOT SAVED (A DAILY, A PUZZLE, A TEST)".to_string()
                } else {
                    match self.save_run(cleared, None) {
                        Ok(w) => format!("SAVED (A NEW SAVE): LOAD PICKS UP AT WAVE {w}"),
                        Err(e) => format!("COULD NOT SAVE: {e}"),
                    }
                };
                self.hud.toasts.push((msg, 2, 0.0));
                self.menu = None;
            }
            menu::Outcome::SaveFeedback => {
                let msg = match (self.telemetry.as_ref().and_then(|t| t.path()), warroom::data_dir()) {
                    (Some(src), Some(dir)) => {
                        let fb = dir.join("feedback");
                        let _ = std::fs::create_dir_all(&fb);
                        let name = src.file_name().unwrap_or_else(|| std::ffi::OsStr::new("session.jsonl"));
                        let dst = fb.join(name);
                        match std::fs::copy(src, &dst) {
                            Ok(_) => format!("FEEDBACK SAVED: {}", dst.display()),
                            Err(e) => format!("COULD NOT COPY LOG: {e}"),
                        }
                    }
                    _ => "NO SESSION FILE TO EXPORT IN THIS RUN".to_string(),
                };
                if let Some(m) = self.menu.as_mut() {
                    m.note = msg;
                }
            }
            menu::Outcome::LoadSlot(i) => {
                if let Some(name) = self.menu.as_ref().and_then(|m| m.saves.get(i)).map(|s| s.0.clone()) {
                    self.relaunch_with(&["--load", &name], el);
                }
            }
            menu::Outcome::DeleteSlot(_) => {
                if let (Some(name), Some(dir)) = (self.menu.as_mut().and_then(|m| m.deleted.take()), warroom::data_dir()) {
                    runsave::delete_slot(&dir, &name);
                    println!("[save] deleted {name}");
                }
            }
            menu::Outcome::KeysChanged => save_keys(&self.input.bindings, self.input.sens),
            menu::Outcome::FeelChanged => {
                if let Some(m) = self.menu.as_ref() {
                    self.feel = m.feel;
                }
                save_feel(self.feel);
                self.apply_feel();
                save_prefs();
            }
            menu::Outcome::VolumesChanged => {
                if let Some(m) = self.menu.as_ref() {
                    self.volumes = m.volumes;
                }
                self.audio.set_volumes(self.volumes[0], self.volumes[1], self.volumes[2]);
                save_volumes(self.volumes);
            }
            menu::Outcome::Nothing => {}
        }
    }

    pub(crate) fn newgame_outcome(&mut self, el: &ActiveEventLoop, o: newgame::Outcome) {
        match o {
            newgame::Outcome::Nothing => {}
            newgame::Outcome::Quit => self.finish(el),
            // today's seeded table: start the game again with --daily (the world is built from the seed at launch)
            newgame::Outcome::Daily => self.relaunch("--daily", el),
            newgame::Outcome::CarrierMode => self.relaunch("--carrier-mode", el),
            newgame::Outcome::CarrierDuel => self.relaunch("--carrier-duel", el),
            newgame::Outcome::Mode(i, host) => {
                if let Some((slug, _, _)) = modes::list().get(i) {
                    // your newest saved bot goes in (or the starter, with no save)
                    let build = warroom::data_dir().and_then(|d| runsave::read(&d)).map(|(_, b)| b.to_string_lossy().to_string());
                    match build {
                        Some(b) if host => self.relaunch_with(&["--host", "--mode", slug, "--build", &b], el),
                        None if host => self.relaunch_with(&["--host", "--mode", slug], el),
                        Some(b) => self.relaunch_with(&["--mode", slug, "--build", &b], el),
                        None => self.relaunch_with(&["--mode", slug], el),
                    }
                }
            }
            newgame::Outcome::LanLook => {
                let found = pixbots_net::discover::discover(std::time::Duration::from_millis(700));
                if let Some(n) = self.newgame.as_mut() {
                    n.servers = found.iter().map(|(a, i)| (a.to_string(), i.name.to_uppercase(), format_lan_row(i))).collect();
                    n.sel = n.sel.min(n.servers.len() + 1);
                }
            }
            newgame::Outcome::LanJoin(i) => {
                if let Some(addr) = self.newgame.as_ref().and_then(|n| n.servers.get(i)).map(|s| s.0.clone()) {
                    // your newest saved bot goes in (or the starter, with no save)
                    let build = warroom::data_dir().and_then(|d| runsave::read(&d)).map(|(_, b)| b.to_string_lossy().to_string());
                    match build {
                        Some(b) => self.relaunch_with(&["--connect", &addr, "--build", &b], el),
                        None => self.relaunch_with(&["--connect", &addr], el),
                    }
                }
            }
            newgame::Outcome::LanTyped => {
                let typed = self.newgame.as_ref().map(|n| n.typed.clone()).unwrap_or_default();
                let addr = lan::resolve(&typed).unwrap_or(typed);
                if addr.ends_with(&format!(":{}", pixbots_net::LOBBY_PORT)) {
                    // a lobby: its games join the list
                    let listed = pixbots_net::lobby::list(&addr);
                    if let Some(n) = self.newgame.as_mut() {
                        match listed {
                            Ok(v) => {
                                for l in v {
                                    let i = &l.info;
                                    n.servers.push((l.addr.clone(), i.name.to_uppercase(), format_lan_row(i)));
                                }
                                n.typed = format!("{addr}: LISTED");
                            }
                            Err(e) => n.typed = format!("{addr}: {}", e.to_string().to_uppercase()),
                        }
                    }
                } else {
                    let build = warroom::data_dir().and_then(|d| runsave::read(&d)).map(|(_, b)| b.to_string_lossy().to_string());
                    match build {
                        Some(b) => self.relaunch_with(&["--connect", &addr, "--build", &b], el),
                        None => self.relaunch_with(&["--connect", &addr], el),
                    }
                }
            }
            newgame::Outcome::LanHost(kind) => {
                let build = warroom::data_dir().and_then(|d| runsave::read(&d)).map(|(_, b)| b.to_string_lossy().to_string());
                match build {
                    Some(b) => self.relaunch_with(&["--host", "--game-type", kind, "--build", &b], el),
                    None => self.relaunch_with(&["--host", "--game-type", kind], el),
                }
            }
            newgame::Outcome::Lesson(i) => {
                if let Some(id) = self.school.course.lessons.get(i).map(|l| l.id.clone()) {
                    self.relaunch_with(&["--lesson", &id], el);
                }
            }
            newgame::Outcome::Load => self.menu = Some(menu::Menu::load_only(save_list())),
            newgame::Outcome::Settings => {
                let mut m = menu::Menu::settings_only();
                m.volumes = self.volumes;
                m.feel = self.feel;
                self.menu = Some(m);
            }
            newgame::Outcome::QuickStart => {
                if let Some(((m, b), d)) = self.newgame.as_ref().and_then(|n| n.last.map(|l| (l, n.difficulty))) {
                    self.story.training = false;
                    self.school.lesson = None;
                    self.school.lesson_base = None;
                    self.set_difficulty(d);
                    self.apply_pick(m, b);
                }
            }
            newgame::Outcome::Start(m, b, d) => {
                save_pick(m, b, d);
                self.set_difficulty(d);
                self.apply_pick(m, b);
                if let Some(tr) = self.telemetry.as_mut() {
                    let maker = newgame::MAKERS.get(m).map_or("unknown", |mk| mk.name);
                    let diff = format!("{:?}", self.world.difficulty()).to_lowercase();
                    tr.new_game_start(self.time.run_time, maker, &diff, !self.frank.welcomed);
                }
                if self.story.book.is_some() {
                    if let Some(first) = self.school.course.opening(None) {
                        self.story.training = true;
                        self.school.lesson = training::Run::new(&self.school.course, &first.id);
                        self.school.lesson_base = None;
                    }
                }
            }
        }
    }

    /// Back from photo mode: the game's own tilt-shift again, and the game runs on.
    pub(crate) fn leave_photo(&mut self) {
        self.photo = None;
        self.input.held = Default::default();
        if let Some(g) = &self.gl {
            g.scene.set_samples(if self.feel[menu::SMOOTH] { self.args.gfx.samples } else { 1 });
            g.scene.set_post(self.args.gfx.post && self.feel[4], self.args.gfx.tilt, self.args.gfx.bloom);
            g.scene.set_bases([self.feel[5], self.feel[6], self.feel[7]]);
        }
        println!("[photo] off");
    }

    /// Whether the outside drive cameras are on screen, which the wheel and the middle button zoom.
    pub(crate) fn zoomable(&self) -> bool {
        !self.camera.freecam && !self.in_garage() && !self.args.rules.carrier_mode && self.photo.is_none() && !self.camera.mode.is_first_person()
    }

    /// The middle button: held and slid it zooms the outside cameras, a quick tap fires everything once. With no camera to zoom it fires while held.
    pub(crate) fn middle_button(&mut self, down: bool) {
        if down && self.zoomable() {
            self.camera.drive_zoom.press(Instant::now());
        } else if down {
            self.input.held.set(Action::Fire2, true);
        } else {
            if self.camera.drive_zoom.release(Instant::now()) {
                self.input.tap_alpha = 2;
            }
            self.input.held.set(Action::Fire2, false);
        }
    }
}
