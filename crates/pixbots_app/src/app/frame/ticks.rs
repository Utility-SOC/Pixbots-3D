//! The sim's ticks: this frame's time turned into steps, and what each step told the app.

use crate::*;

impl App {
    /// The game mode asked for on the command line, started once there is a build.
    pub(super) fn start_game_mode(&mut self) {
        if self.net.game_mode.is_none() && self.args.run.mode.is_some() && !self.args.lan.host && self.args.lan.connect.is_none() {
            if let Some(build) = self.build.clone() {
                let slug = self.args.run.mode.clone().unwrap_or_default();
                let seed = self.args.run.seed.unwrap_or_else(|| std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs()));
                match modes::ModePlay::new(&slug, build, seed) {
                    Some(m) => self.net.game_mode = Some(m),
                    None => {
                        self.hud.toasts.push((format!("THERE IS NO GAME MODE CALLED {}", slug.to_uppercase()), 3, 0.0));
                        self.args.run.mode = None;
                    }
                }
                self.foes.roster.builds.truncate(self.foes.roster.base_len);
                self.close_garage();
            }
        }
    }

    /// Test options that make something happen on the table.
    pub(super) fn staged_events(&mut self) {
        if self.args.cat.now && !self.frank.cat_shown && self.world.mechs().len() > 1 {
            self.frank.cat_shown = true;
            let p = self.world.mechs()[0].pos;
            self.world.debug_cat_visit([p[0] + 60.0, p[2] - 80.0], self.args.cat.skip);
            if self.args.cat.angry {
                self.world.debug_cat_hostile();
            }
            if let Some(secs) = self.args.cat.play {
                self.world.debug_cat_play(1, secs);
            }
        }
        if self.args.bot.loot_demo && !self.shoot.topple_done && self.world.mechs().len() > 3 {
            // debug: destroy the wave at once to show the drops, and open the grant panel with a few items already granted
            self.world.debug_kill_enemies();
            self.debug.open = true;
            for (t, r) in [("Amplifier", 3u8), ("Splitter", 1), ("Shield Generator", 4)] {
                self.world.debug_grant(pixbots_sim::LootDrop::Tile(pixbots_sim::LootTile::new(t, r)));
            }
            self.shoot.topple_done = true;
        }
        if self.args.shots.topple && !self.shoot.topple_done && self.world.mechs().len() > 3 {
            // debug: cut the spine of every enemy once the wave has spawned
            for j in 1..self.world.mechs().len() {
                self.world.debug_cut_spine(j);
            }
            self.shoot.topple_done = true;
        }
    }

    /// The notices for what was picked up, used or petted.
    pub(super) fn table_notices(&mut self, snap: &pixbots_sim::Snapshot) {
        for d in &snap.picked {
            match d {
                pixbots_sim::LootDrop::Tile(t) if pixbots_sim::loot::is_plumbing(&t.tile_type) => {
                    self.hud.toasts.push((format!("+{} SCRAP ({})", pixbots_sim::world::scrap_value(t.rarity), t.tile_type.to_uppercase()), d.rarity(), 0.0));
                }
                _ => self.hud.toasts.push((d.label(), d.rarity(), 0.0)),
            }
        }
        for e in &snap.powers.events {
            use pixbots_sim::powerup::PowerEvent as P;
            let (text, tier) = match e {
                P::Picked(k) => (format!("POWER-UP: {}  ({})", k.name(), k.blurb().to_uppercase()), 3),
                P::Used(k) => (format!("{}!", k.name()), 4),
                P::Full(k) => (format!("POWER-UP SLOTS FULL: USE ONE (G) TO TAKE THE {}", k.name()), 1),
                P::Expired(n) => (format!("{n} POWER-UP{} UNUSED: GONE WITH THE BLOCK", if *n == 1 { "" } else { "S" }), 1),
            };
            self.hud.toasts.push((text, tier, 0.0));
        }
        if self.hud.toasts.len() > 6 {
            let n = self.hud.toasts.len() - 6;
            self.hud.toasts.drain(..n);
        }
        if snap.cat.is_some() && !self.frank.cat_seen {
            self.hud.toasts.push(("MAJOR TOM IS ON THE TABLE".to_string(), 3, 0.0));
        }
        if let Some(c) = &snap.cat {
            if std::env::var("CATDBG").is_ok() && snap.tick.is_multiple_of(30) {
                println!("[cat] tick {} phase {:?} t {:.2}", snap.tick, c.phase, c.t);
            }
        }
        self.frank.cat_seen = snap.cat.is_some();
        if snap.cat_events.iter().any(|e| matches!(e, pixbots_sim::cat::CatEvent::Petted)) {
            self.hud.toasts.push(("MAJOR TOM APPROVES. LUCKY FIND.".to_string(), 3, 0.0));
        }
    }

    /// Cubes shot off or cut loose leave the drawn bots too.
    pub(super) fn lose_cubes(&mut self, snap: &pixbots_sim::Snapshot) {
        for h in &snap.hits {
            if let (Some((_, cell)), Some(v)) = (h.destroyed, self.views.get_mut(h.mech as usize)) {
                v.dead.insert(cell);
                v.dirty = true;
            }
        }
        for d in &snap.detached {
            if let Some(v) = self.views.get_mut(d.mech as usize) {
                v.dead.insert(d.cell); // cubes cut off from the core fall away: gone from the mesh, thrown as debris
                v.dirty = true;
            }
        }
    }

    /// Run the sim ticks this frame's time covers, and keep the newest snapshot.
    pub(super) fn run_sim(&mut self, dt: Duration) {
        // Fixed-step sim, driven through the local transport (same path a network host would use).
        // the garage open (Tab) stops the game: in the middle of a wave nothing shoots at you while you look at the build, and in the 5 s breather the countdown to
        // the next wave waits, so a wave never starts under an open garage
        let story_pause =
            self.link.last_snap.as_ref().is_some_and(|s| sim_paused(self.garage, self.story.cutscene.is_some(), s.game.phase, s.game.auto_next.is_some()));
        self.pad_frame();
        // any garage stops the game, the one between waves too (the user, 2026-11-27: "if the simulation could just pause while I'm in the garage"):
        // only a press of Start (Enter, or the garage's button) runs it, so that press reaches the table and the next wave begins
        let starting = self.input.held.held(Action::Confirm) || self.input.confirm_pulse.get() > 0;
        let garage_pause = self.in_garage() && self.cup.run.is_none() && !starting;
        if (self.menu.is_none() && !self.newgame_open() && !story_pause && !garage_pause && self.photo.is_none()) || self.link.last_snap.is_none() {
            self.time.acc += dt.as_secs_f64().min(0.25);
        } else {
            self.time.acc = 0.0; // the pause menu: the game stands still
            if !self.in_garage() && self.photo.is_none() {
                // the hand moves the pointer there, not the aim: kept, it would all be thrown at the torso on the first tick after
                // (the garage and photo mode read it themselves, later in the frame)
                self.input.mouse_dx = 0.0;
                self.input.mouse_dy = 0.0;
            }
        }
        // debug grants (F4 panel) land at once, paused or not: they used to wait for a sim tick, and the garage now stops the sim, so a tile or
        // part granted in the garage never arrived (2026-11-28)
        for d in std::mem::take(&mut self.debug.grants) {
            self.world.debug_grant(d);
        }
        let step = 1.0 / TICK_HZ as f64;
        self.start_game_mode();
        // a LAN match: the server keeps time, so every tick that has arrived runs now (no pause, garage or hit-stop: the world is shared)
        self.lan_frame();
        let lan_you = self.net.lan.as_ref().and_then(|l| l.you);
        if lan_you.is_some() {
            self.time.acc = self.net.lan.as_ref().map_or(0, |l| l.waiting_ticks()) as f64 * step + step * 0.5;
        }
        while self.time.acc >= step {
            // hit-stop (feel.rs): the world holds still for a few frames after a kill; it runs on after, nothing is lost
            if self.juice.hitstop > 0 && lan_you.is_none() && self.net.game_mode.is_none() {
                self.juice.hitstop -= 1;
                self.time.acc -= step;
                continue;
            }
            let c = self.make_command();
            self.link.client.send_command(c);
            self.link.cmd_buf.clear();
            self.link.server.drain_commands(&mut self.link.cmd_buf);
            if self.autopilot {
                // the AI flies the player's bot (scripted footage): its commands must not be overridden by an idle keyboard's
                self.link.cmd_buf.retain(|c| c.player != 0 || c.buttons & pixbots_sim::command::BTN_CONFIRM != 0);
            }
            let t0 = Instant::now();
            // a LAN match runs its own world (lan.rs); the game's own stands still meanwhile
            let lan_snap =
                if lan_you.is_some() { self.net.lan.as_mut().and_then(|l| l.run_tick(c, &mut self.net.kinds, &mut self.foes.roster.builds)) } else { None };
            if lan_you.is_some() && lan_snap.is_none() {
                self.time.acc -= step;
                continue;
            }
            let lan_snap = match self.net.game_mode.as_mut() {
                Some(m) => {
                    let told = m.step(c, &mut self.foes.roster.builds);
                    self.hud.toasts.extend(told.toasts.into_iter().map(|t| (t, 2, 0.0)));
                    if let Some(g) = self.gl.as_ref() {
                        *g.scene.banner.borrow_mut() = told.banner;
                    }
                    Some(told.snap)
                }
                None => {
                    if let (Some(l), Some(g)) = (self.net.lan.as_ref(), self.gl.as_ref()) {
                        *g.scene.banner.borrow_mut() = l.banner();
                    }
                    lan_snap
                }
            };
            if lan_snap.is_none() {
                self.world.set_damage_cap(self.feel[menu::DAMAGE_CAP]);
                self.world.tick(&self.link.cmd_buf);
            }
            for e in self.world.cat_events().to_vec() {
                self.on_cat_event(e);
            }
            if let Some(r) = self.world.take_rescue() {
                // the safety net lifted a pinned player out: say so, and log what the bot and its surroundings were (so the cause can be found)
                println!("[stuck] held {:.0} s trying to move at ({:.0}, {:.0}); lifted to ({:.0}, {:.0}). toppled={} frozen={} legs={:.2}/{:.2} enemies within 20 m={} pillar within 12 m={}", pixbots_sim::world::STUCK_SECONDS, r.from[0], r.from[2], r.to[0], r.to[2], r.toppled, r.frozen, r.regions[4], r.regions[5], r.enemies_within_20, r.pillar_within_12);
                self.hud.toasts.push(("STUCK: LIFTED OUT".to_string(), 2, 0.0));
            }
            self.time.stats.push_tick(t0.elapsed().as_secs_f32() * 1000.0);
            self.staged_events();
            let snap = lan_snap.unwrap_or_else(|| self.world.snapshot());
            self.table_notices(&snap);
            self.effects.ingest(&snap);
            let bosses: Vec<bool> =
                snap.mechs.iter().map(|m| self.world.director().templates.get((m.kind as usize).wrapping_sub(1)).is_some_and(|t| t.boss)).collect();
            self.juice.ingest(&snap, &bosses);
            self.sounds_for(&snap);
            self.lose_cubes(&snap);
            self.link.server.send_snapshot(snap);
            self.time.acc -= step;
        }
        // Keep the newest snapshot: frames that run between sim ticks must still draw the scene.
        if let Some(n) = self.link.client.latest_snapshot() {
            self.link.last_snap = Some(n);
        }
    }
}
