//! The steps of a frame around the sim: the story, the tips, the boards and the views.

use crate::*;

impl App {
    /// The test option that presses keys on the title and the pick.
    pub(super) fn new_game_keys(&mut self, el: &ActiveEventLoop) {
        if let Some(keys) = self.args.screens.new_game_keys.take() {
            for tok in keys.split(',').map(str::trim) {
                use winit::keyboard::KeyCode;
                let code = match tok {
                    "enter" => KeyCode::Enter,
                    "esc" => KeyCode::Escape,
                    "up" => KeyCode::ArrowUp,
                    "down" => KeyCode::ArrowDown,
                    "tab" => KeyCode::Tab,
                    "skip" => {
                        self.story.cutscene = None;
                        if let Some(n) = self.newgame.as_mut() {
                            n.intro_done();
                        }
                        continue;
                    }
                    _ => continue,
                };
                if self.newgame_open() || self.newgame.as_ref().is_some_and(|n| n.stage == newgame::Stage::Title) {
                    let o = self.newgame.as_mut().map(|n| n.key(code)).unwrap_or(newgame::Outcome::Nothing);
                    self.newgame_outcome(el, o);
                }
            }
        }
    }

    /// The garage roll and, on a budget, what the coming wave allows.
    pub(super) fn garage_roll(&mut self, dt: Duration) {
        // masochism's ON A BUDGET: the garage keeps the bot within the coming wave's point budget
        if masochism::level(self.args.rules.masochism).budget {
            let next = self.world.director().wave + 1;
            if let Some(s) = self.session.as_mut() {
                s.editor.budget = Some(pixbots_build::budget::budget(next));
            }
        }
        // The garage roll: plates roll up into the mech when the garage closes, and unroll when it opens (about 1.6 s).
        let (open, step) = (self.in_garage(), dt.as_secs_f32().min(0.1) / GARAGE_ROLL_SECONDS);
        if !open && self.net.range.is_none() {
            // the 3D view is for one visit: left on, every later garage opened without the workbench (the owner, 2027-01-01: "the garage isn't
            // taking me to the garage")
            self.flat.on = self.flat.opens;
        }
        self.flat.unroll = match self.args.shots.garage_u {
            Some(u) => u,
            None if self.flat.on => {
                if open {
                    1.0
                } else {
                    0.0
                }
            } // the flat screen needs no roll: it is up at once
            None if open => (self.flat.unroll + step).min(1.0),
            None => (self.flat.unroll - step).max(0.0),
        };
    }

    /// What a wave's end sets off: the draft, the story, the pay and the autosave.
    pub(super) fn wave_events(&mut self) {
        // each time a wave ends: queue its story beat and pay the paint money (whether or not Frank is talking)
        if let Some((phase, wave, auto)) = self.link.last_snap.as_ref().map(|sn| (sn.game.phase, sn.game.wave, sn.game.auto_next.is_some())) {
            if self.frank.phase != Some(phase) {
                if phase == pixbots_sim::Phase::Cleared {
                    // the draft: three tiles to choose from (`draft_frame` holds the next wave until the player has answered)
                    if self.args.rules.draft && self.game_enabled && self.cup.run.is_none() && self.draft.wave_cleared(wave) {
                        if let Some(tr) = self.telemetry.as_mut() {
                            tr.log_event(self.time.run_time, "draft_offer", &format!("\"wave\":{wave}"));
                        }
                    }
                    if let Some((data, state)) = self.story.book.as_mut() {
                        state.on_wave_cleared(data, wave);
                        self.story.wave = self.story.wave.max(wave);
                    }
                    // (a Training lesson's waves pay nothing: the lessons pay by chapter)
                    let (was_open, earned) = (self.paint.open, if self.school.lesson.is_none() { self.paint.on_wave_cleared(wave) } else { 0 });
                    save_paint(&self.paint);
                    println!(
                        "[paint] wave {} cleared: +{earned} money ({} in the wallet){}",
                        wave,
                        self.paint.money,
                        if self.paint.open && !was_open { ", the paint shop is open" } else { "" }
                    );
                    // the run is saved at every wave cleared (not during a tournament: its matches are not waves of the run)
                    if self.saves_runs() && self.cup.run.is_none() {
                        match self.save_run(true, Some(runsave::AUTO)) {
                            Ok(w) => println!("[save] autosaved: LOAD picks up at wave {w}"),
                            Err(e) => eprintln!("[save] could not save the run: {e}"),
                        }
                    }
                }
                self.frank.phase_tag = Some(match phase {
                    pixbots_sim::Phase::Ready => "first_garage",
                    pixbots_sim::Phase::Cleared if !auto => "garage_return",
                    pixbots_sim::Phase::GameOver => "after_death_core",
                    _ => "",
                });
                self.frank.phase = Some(phase);
            }
        }
        // continuous waves: the story beat that would have played as the garage was left plays in the breather instead (a note, or a short scene that
        // holds the next wave back until it is over or skipped with Esc)
        if let Some((wave, true)) =
            self.link.last_snap.as_ref().map(|s| (s.game.wave, s.game.phase == pixbots_sim::Phase::Cleared && s.game.auto_next.is_some()))
        {
            if self.story.gate_wave != wave && self.story.cutscene.is_none() {
                self.story.gate_wave = wave;
                self.story_gate();
            }
        }
    }

    /// Frank says his line when something new happened.
    pub(super) fn frank_tip(&mut self) {
        if let (Some(frank), Some(sn)) = (self.frank.tips.as_mut(), self.link.last_snap.as_ref()) {
            let mut tag: Option<&str> = self.frank.phase_tag.take().filter(|t| !t.is_empty());
            let m = &sn.mechs[0];
            if m.toppled && !self.frank.toppled {
                tag = Some("after_topple");
            }
            self.frank.toppled = m.toppled;
            if m.weapon == 3 && !self.frank.nuke_seen {
                self.frank.nuke_seen = true;
                tag = Some("first_nuke");
            }
            if let Some(tag) = tag {
                if let Some(line) = frank.say(tag, self.time.run_time) {
                    self.frank.note = Some((line.text, 0.0, line.topic));
                }
            }
        }
    }

    /// What the scrolling boards on the table's wall say.
    pub(super) fn ad_boards(&mut self) {
        // the table wall's scrolling ad boards come on in the later waves of the story
        // (a tournament always has them, led by its league and sponsor)
        let tour = self.cup.run.as_ref().map(|r| r.info.number);
        let table = self.world.table_family();
        // (the wave on the table counts too: a run started at a later wave has its boards before its first clear)
        let ad_wave = self.story.wave.max(self.link.last_snap.as_ref().map_or(0, |s| s.game.wave));
        if ad_wave != self.market.ticker_wave
            || self.market.ticker_wave == u32::MAX
            || tour != self.market.ticker_tournament
            || Some(table) != self.market.ticker_table
        {
            self.market.ticker_wave = ad_wave;
            self.market.ticker_tournament = tour;
            self.market.ticker_table = Some(table);
            let stages = pixbots_build::tables::stages();
            let table_ads = stages.look(table).and_then(|l| l.ads.clone()).unwrap_or_default();
            let mut lines = self.story.book.as_ref().and_then(|(d, _)| d.ticker_lines_with(ad_wave, &table_ads));
            if let Some(run) = &self.cup.run {
                // a tournament's boards are its sponsor's alone: the league, then the sponsor's name between each of its slogans
                lines = Some(sponsor_boards(&pixbots_tournament::schedule::league_name(&run.info), run.info.sponsor, stages.sponsor_ads(run.info.sponsor)));
            }
            let text = lines.map(|l| l.join("\n"));
            if let Some(g) = self.gl.as_ref() {
                g.scene.set_ticker(text);
            }
        }
    }

    /// The block builder, the kit sculptor and the paint bench.
    pub(super) fn studio_frame(&mut self) {
        if let Some(g) = &self.gl {
            let px = [g.size.0 as f32 * 0.5 + self.flat.cursor[0], g.size.1 as f32 * 0.5 + self.flat.cursor[1]];
            if let Some(b) = self.studio.builder.as_mut() {
                b.pick(px, g.size);
                g.scene.set_builder(Some(b.frame()));
            }
            let (ctrl_down, shift_down) = (self.input.ctrl_down, self.input.shift_down);
            if let Some(sc) = self.studio.sculptor.as_mut() {
                if self.studio.dragging {
                    sc.stroke(self.input.mouse_px, g.size, ctrl_down, shift_down);
                } else {
                    sc.pick(self.input.mouse_px, g.size);
                }
                g.scene.set_sculpt(Some(sc.frame()));
            }
            g.scene.set_paint_bench(self.studio.paint_shop_open.then(|| self.paint_shop_lines()));
        }
    }

    /// The commander's view slides with the arrow keys and at the window's edges.
    pub(super) fn pan_command_view(&mut self, dt: Duration) {
        if self.args.rules.carrier_mode && self.world.rts_pilot().is_none() {
            let spd = self.command.zoom * 0.75 * dt.as_secs_f32();
            if self.command.pan_keys[0] {
                self.command.pan[1] -= spd;
            }
            if self.command.pan_keys[1] {
                self.command.pan[1] += spd;
            }
            if self.command.pan_keys[2] {
                self.command.pan[0] -= spd;
            }
            if self.command.pan_keys[3] {
                self.command.pan[0] += spd;
            }
            if let Some(size) =
                self.gl.as_ref().map(|g| g.size).filter(|_| self.input.cursor_inside && !self.in_garage() && self.menu.is_none() && !self.bay.setup_open)
            {
                let [x, y] = edge_scroll(self.input.mouse_px, size);
                self.command.pan = [self.command.pan[0] + x * spd, self.command.pan[1] + y * spd];
            }
            if let Some(half) = self.link.last_snap.as_ref().map(|s| s.extents) {
                self.command.pan = [self.command.pan[0].clamp(-half[0], half[0]), self.command.pan[1].clamp(-half[1], half[1])];
            }
        }
    }

    /// The room, the shelves, the key names and the subtitle.
    pub(super) fn scene_settings(&mut self, radio_waits: bool) {
        if let Some(g) = &self.gl {
            g.scene.set_packet_mode(self.args.rules.packets);
            g.scene.set_hint_keys(
                [Action::UsePower, Action::NextPower, Action::DroneOrders, Action::Cloak, Action::Smoke, Action::HealPulse]
                    .map(|a| self.input.bindings.key_for(a).map_or("-".to_string(), menu::key_name)),
            );
            let (theme, room) = self.look();
            g.scene.set_look(theme, room); // the table changes with the waves and for tournaments
            g.scene.set_shelves(self.shop_levels());
            g.scene.set_lineup(self.args.shots.lineup, self.args.shots.orbit);
            let hostile = self.link.last_snap.as_ref().and_then(|s| s.cat).is_some_and(|c| c.phase == pixbots_sim::cat::Phase::Hostile);
            g.scene.set_subtitle(match (&self.hud.subtitle, hostile) {
                _ if self.photo.is_some() => self.photo.as_ref().filter(|p| !p.want).map(|p| p.hint()),
                (Some(_), _) if radio_waits => None,
                (Some((t, _)), _) => Some(t.clone()),
                (None, true) => Some("MAJOR TOM IS NOT HAPPY".to_string()),
                _ => None,
            });
        }
    }
}
