//! The frame on the screen: which camera, which bots, and the pictures saved from it.

use crate::*;

impl App {
    /// Save the picture `--shot` asked for; true when that was the last one and the game is closing.
    pub(super) fn take_shot(&mut self, el: &ActiveEventLoop) -> bool {
        let Some(g) = &self.gl else { return false };
        let Some(path) = self.args.shots.shot.clone() else { return false };
        // Wait until the scene has really been drawn into the offscreen buffer (the first frames can precede the first sim snapshot).
        // Burst mode: capture `burst` frames spread across `span` consecutive frames, as PPM files PATH_0.. (then exit).
        if self.shoot.scenario.is_some() || self.shoot.scenario_finished {
            if let (Some((file, append)), Some(fbo)) = (self.shoot.scenario_shot.take(), self.shoot.fbo) {
                let _ = std::fs::write(&file, shots::read_ppm(&g.gl, Some(fbo), g.size));
                self.stamp_shot(&file, &format!("{}.txt", path.trim_end_matches(".ppm")), append);
            }
            if self.shoot.scenario_finished && self.shoot.scenario_shot.is_none() {
                println!("[scenario] done");
                self.done = true;
                el.exit();
                return true;
            }
        }
        let ready = self.shoot.scenario.is_none() && !self.shoot.scenario_finished && self.shoot.fbo.is_some() && self.shot_ready();
        let burst_active = self.args.shots.burst > 0 && ready;
        if burst_active {
            let step = (self.args.shots.span / self.args.shots.burst.max(1)).max(1);
            let due = match self.args.shots.burst_every {
                Some(_) => self.sim_seconds() >= *self.shoot.burst_next.get_or_insert(self.sim_seconds()),
                None => self.shoot.burst_frame.is_multiple_of(step),
            };
            if due && self.shoot.burst_done < self.args.shots.burst {
                let out = shots::read_ppm(&g.gl, self.shoot.fbo, g.size);
                if std::env::var_os("PB_DEBUG_FX").is_some() {
                    println!("[fx] frame {}: flashes {:?}", self.shoot.burst_done, self.effects.flashes.iter().map(|f| (f.pos, f.size)).collect::<Vec<_>>());
                    if let Some(sn) = &self.link.last_snap {
                        println!("[fx]   shots {:?}", sn.shots.iter().map(|s| (s.pos, s.vel)).take(6).collect::<Vec<_>>());
                    }
                }
                let base = path.trim_end_matches(".ppm");
                let file = format!("{base}_{}.ppm", self.shoot.burst_done);
                let _ = std::fs::write(&file, out);
                self.stamp_shot(&file, &format!("{base}.txt"), self.shoot.burst_done > 0);
                if let Some(e) = self.args.shots.burst_every {
                    self.shoot.burst_next = Some(self.sim_seconds() + e.max(0.0));
                }
                self.shoot.burst_done += 1;
            }
            self.shoot.burst_frame += 1;
            if self.shoot.burst_done >= self.args.shots.burst {
                self.done = true;
                el.exit();
                return true;
            }
        } else if self.args.shots.burst == 0 && ready {
            // Save the back buffer as a binary PPM (convert with ImageMagick), then exit. Used for visual checks.
            let out = shots::read_ppm(&g.gl, self.shoot.fbo, g.size);
            println!("[shot] {}x{}, GL error {}", g.size.0, g.size.1, g.gl.get_error());
            let _ = std::fs::write(&path, out);
            self.stamp_shot(&path, &format!("{}.txt", path.trim_end_matches(".ppm")), false);
            self.done = true;
            el.exit();
            return true;
        }
        false
    }

    /// Photo mode's picture, saved as a PNG.
    pub(super) fn save_photo(&mut self) {
        let Some(g) = &self.gl else { return };
        if self.photo.as_ref().is_some_and(|p| p.want) {
            let fbo = if self.args.shots.shot.is_some() { self.shoot.fbo } else { None };
            let rgba = shots::read_rgba(&g.gl, fbo, g.size);
            let unix = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
            let note = match photo::photo_dir()
                .ok_or_else(|| "NO HOME FOLDER".to_string())
                .and_then(|d| photo::encode_png(g.size.0, g.size.1, &rgba).and_then(|png| photo::save(&d, unix, &png)))
            {
                Ok(path) => {
                    println!("[photo] saved {}", path.display());
                    format!("SAVED {}", path.file_name().map_or(String::new(), |n| n.to_string_lossy().to_uppercase()))
                }
                Err(e) => {
                    eprintln!("[photo] could not save: {e}");
                    format!("COULD NOT SAVE: {}", e.to_uppercase())
                }
            };
            if let Some(p) = self.photo.as_mut() {
                p.want = false;
                p.note = Some((note, 0.0));
            }
        }
    }

    /// Put the finished picture on the window, and the numbers in its title.
    pub(super) fn show_frame(&mut self, (x, z): (f32, f32)) {
        if let Some(g) = &self.gl {
            g.gl.bind_framebuffer(glow::FRAMEBUFFER, None);
        }
        self.save_photo();
        let Some(g) = &self.gl else { return };
        if let Some(surface) = &g.surface {
            let _ = surface.swap_buffers(&g.ctx);
        }
        if self.hud.show_stats && self.time.last_title.elapsed() > Duration::from_millis(500) {
            let ms = self.time.stats.frame_ms.last().copied().unwrap_or(0.0);
            let (px, pz) = (x, z);
            let fps = 1000.0 / ms.max(0.001);
            let msg = match self.link.last_snap.as_ref().map(|s| s.game).filter(|_| self.game_enabled) {
                Some(gv) => match gv.phase {
                    pixbots_sim::Phase::Ready => "GARAGE - press Enter to start wave 1 (Tab views, mouse orbits)".to_string(),
                    pixbots_sim::Phase::Fighting => format!("WAVE {} | enemies {} | score {}", gv.wave, gv.enemies_left, gv.score),
                    pixbots_sim::Phase::Cleared => format!("WAVE {} CLEARED | score {} | Enter: wave {}", gv.wave, gv.score, gv.wave + 1),
                    pixbots_sim::Phase::GameOver => format!("CORE DESTROYED on wave {} | score {} | Enter: restart", gv.wave, gv.score),
                },
                None => String::new(),
            };
            if let Some(win) = &g.window {
                win.set_title(&format!("Pixbots-3D | {msg} | {:.0} fps | pos {:.0},{:.0}", fps, px, pz));
            }
            self.time.last_title = Instant::now();
        }
    }

    /// The carrier game, here or in a LAN match.
    pub(super) fn carrier_game(&self) -> bool {
        self.args.rules.carrier_mode
            || self.net.lan.as_ref().is_some_and(|l| l.playing() && l.settings.as_ref().is_some_and(|s| s.game_type == pixbots_net::msg::GameType::Carrier))
    }

    /// Which camera this frame is seen through.
    pub(super) fn view(&self, g: &GlState, sn: &pixbots_sim::Snapshot, title: bool) -> View {
        if self.story.cutscene.is_some() {
            View::Cutscene
        } else if let Some(p) = &self.photo {
            View::Free { yaw: p.yaw, pitch: p.pitch, dist: p.dist, focus: None }
        } else if title {
            // the title screen: a low camera swaying slowly round the bot's front three-quarter view, with the bot held in the right
            // third so the menu has the left of the screen
            let t = self.time.clock;
            let m0 = sn.mechs[0];
            let yaw = m0.leg_yaw + 0.55 + 0.45 * (t * 0.11).sin();
            let (right, dist) = ([yaw.cos(), yaw.sin()], 19.0);
            let side = 6.0;
            g.scene.set_night([m0.pos[0], m0.pos[2]], 45.0, 1.0);
            View::Free { yaw, pitch: 0.06, dist, focus: Some([m0.pos[0] - right[0] * side, m0.pos[1], m0.pos[2] - right[1] * side]) }
        } else if self.in_garage() || self.flat.unroll > 0.001 {
            View::Garage {
                orbit: self.camera.orbit,
                unroll: if self.flat.on { 0.0 } else { self.flat.unroll },
                fit: self.views.first().and_then(|v| v.gpu.as_ref()).map_or(0.0, Renderer::roll_radius),
                flat: self.flat.on,
            }
        } else if let Some(c) = sn.cat.filter(|c| c.toy > 0) {
            // a murder scene: the camera swings round Major Tom and his toy (and gives the view back when he is bored)
            let mid = [(c.pos[0] + c.toy_p[0]) * 0.5, 0.0, (c.pos[1] + c.toy_p[2]) * 0.5];
            View::Free { yaw: 0.6 + sn.tick as f32 * 0.011, pitch: 0.38, dist: 115.0, focus: Some(mid) }
        } else if self.carrier_game() {
            match self.world.rts_pilot() {
                Some(pixbots_sim::RtsPilot::Vehicle(vid)) => {
                    if self.is_piloting_carrier() {
                        g.scene.set_rts_selected(&self.command.selected);
                    }
                    let focus = sn.vehicles.iter().find(|v| v.id == vid).map(|v| v.pos).unwrap_or(sn.mechs[0].pos);
                    // a battleship is seen from further off and higher, so the fall of shot is in view
                    let big = sn.vehicles.iter().any(|v| v.id == vid && v.kind == pixbots_sim::vehicle::VehicleKind::Battleship);
                    let (pitch, dist) = if big {
                        ((-sn.mechs[0].aim_pitch * 0.4 + 0.42).clamp(0.2, 0.8), 140.0)
                    } else {
                        ((-sn.mechs[0].aim_pitch + 0.25).clamp(-0.2, 1.35), 50.0)
                    };
                    View::Free { yaw: sn.mechs[0].aim_yaw, pitch, dist, focus: Some(focus) }
                }
                Some(pixbots_sim::RtsPilot::Mech(idx)) => {
                    let focus = sn.mechs.get(idx).map(|b| b.pos).unwrap_or(sn.mechs[0].pos);
                    View::Free { yaw: sn.mechs[0].aim_yaw, pitch: (-sn.mechs[0].aim_pitch + 0.25).clamp(-0.2, 1.35), dist: 45.0, focus: Some(focus) }
                }
                None => {
                    g.scene.set_rts_selected(&self.command.selected);
                    View::Strategic { pan: self.command.pan, zoom: self.command.zoom }
                }
            }
        } else if self.camera.freecam {
            View::Free {
                yaw: self.camera.yaw,
                pitch: self.camera.pitch,
                dist: self.camera.dist,
                focus: if self.args.shots.look_enemy { sn.mechs.get(1).map(|m| m.pos) } else { None },
            }
        } else {
            // The view turns with the hand only while the hand steers the aim. With the torso locked the legs steer it; the free cursor's aim is
            // measured from the torso, so a view that followed it would never come to rest; the autopilot's aim jumps between targets.
            let hand = self.feel[menu::HAND_VIEW] && !self.input.torso_lock && !self.input.cursor_mode && !self.autopilot;
            View::Drive { cam: self.camera.mode, zoom: self.camera.drive_zoom.now, hand }
        }
    }

    /// Every bot to draw, and the decoys' holograms.
    pub(super) fn bot_draws<'a>(&'a self, sn: &pixbots_sim::Snapshot, carrier_view: bool) -> Vec<BotDraw<'a>> {
        let mut bots: Vec<BotDraw> = sn
            .mechs
            .iter()
            .enumerate()
            .filter(|(i, _)| !(*i == 0 && (self.args.shots.lineup.is_some() || carrier_view)))
            .filter_map(|(i, m)| {
                self.views.get(i).and_then(|v| {
                    v.gpu.as_ref().map(|gpu| BotDraw {
                        gpu,
                        pos: m.pos,
                        torso_yaw: m.torso_yaw,
                        leg_yaw: m.leg_yaw,
                        dead: m.dead,
                        drop: m.drop,
                        is_player: i == 0,
                        roll: if i == 0 && !self.flat.on { self.flat.unroll } else { 0.0 },
                        roll_pick: if i == 0 && !self.flat.on { self.flat.roll_pick } else { None },
                        gait: (m.gait_phase, m.gait_amp),
                        toppled: m.toppled,
                        scale: m.s(),
                        flash: self.juice.flash_of(i),
                        ghost: if i != 0 && hidden_by_cloak(m, sn.mechs.first()) {
                            1.0
                        } else if m.stealth > 0.0 && !m.dead {
                            0.6
                        } else {
                            0.0
                        },
                        recoil: self.juice.weight.get(i).map_or(0.0, |w| w.recoil),
                        lean: self.juice.weight.get(i).map_or((0.0, 0.0), |w| w.lean),
                    })
                })
            })
            .collect();
        // the Decoy Projector's holograms: the player's bot, ghostly, walking opposite
        if let (Some(me), Some(gpu)) = (sn.mechs.first(), self.views.first().and_then(|v| v.gpu.as_ref())) {
            for &(at, dyaw) in &sn.decoys {
                bots.push(BotDraw {
                    gpu,
                    pos: at,
                    torso_yaw: dyaw,
                    leg_yaw: dyaw,
                    dead: false,
                    drop: 0.0,
                    is_player: false,
                    roll: 0.0,
                    roll_pick: None,
                    gait: (sn.tick as f32 * 0.2, 0.9),
                    toppled: false,
                    scale: me.s(),
                    flash: 0.0,
                    ghost: 0.5,
                    recoil: 0.0,
                    lean: (0.0, 0.0),
                });
            }
        }
        bots
    }

    /// Draw the scene and the HUD; gives back where the player is.
    pub(super) fn draw_scene(&mut self, snap: Option<&pixbots_sim::Snapshot>) -> (f32, f32) {
        let carrier_bar = self.carrier_ui_active().then(|| self.carrier_bar_view());
        let Some(g) = &self.gl else { return (0.0, 0.0) };
        match snap {
            Some(sn) => {
                if let Some(cs) = &self.story.cutscene {
                    g.scene.set_cutscene(Some(cutscene_frame(cs, self.window_sky())));
                }
                let title = self.newgame.as_ref().is_some_and(|n| n.stage == newgame::Stage::Title) && self.menu.is_none();
                if !title {
                    g.scene.set_night([0.0, 0.0], 1.0, 0.0);
                }
                g.scene.set_photo(self.photo.is_some() || !self.hud.on); // a clean screen: photo mode, or the HUD switched off (H)
                if let Some(p) = &self.photo {
                    g.scene.set_samples(if self.feel[menu::SMOOTH] { self.args.gfx.samples } else { 1 });
                    g.scene.set_post(self.args.gfx.post && self.feel[4], p.tilt_strength(), self.args.gfx.bloom);
                }
                let view = self.view(g, sn, title);
                if self.args.shots.shot.is_some() {
                    if self.shoot.fbo.is_none() || self.shoot.fbo_size != g.size {
                        self.shoot.fbo = shots::picture_target(&g.gl, g.size).map_err(|e| eprintln!("[shot] no offscreen picture: {e}")).ok();
                        self.shoot.fbo_size = g.size;
                    }
                    g.gl.bind_framebuffer(glow::FRAMEBUFFER, self.shoot.fbo);
                }
                // in the carrier game your own bot only marks where the camera is (on the carrier, or inside what you pilot): never drawn
                let carrier_view = self.carrier_game();
                let bots = self.bot_draws(sn, carrier_view);
                g.scene.set_carrier_bar(carrier_bar);
                g.scene.set_carrier_setup(if self.bay.setup_open && self.bay.editing_slot.is_none() && self.menu.is_none() {
                    Some(self.carrier_setup_view())
                } else {
                    None
                });
                g.scene.draw(
                    &g.gl,
                    g.size,
                    sn,
                    &bots,
                    view,
                    self.hud.on && !self.newgame_open() && self.photo.is_none(),
                    self.camera.zoom,
                    self.camera.optics.magnification(),
                    self.hud.theme,
                    self.input.cruise,
                    &self.effects,
                    if self.input.cursor_mode && !self.camera.freecam && !self.in_garage() {
                        Some([g.size.0 as f32 * 0.5 + self.input.cursor[0], g.size.1 as f32 * 0.5 + self.input.cursor[1]])
                    } else {
                        None
                    },
                );
                (sn.mechs[0].pos[0], sn.mechs[0].pos[2])
            }
            None => (0.0, 0.0),
        }
    }
}
