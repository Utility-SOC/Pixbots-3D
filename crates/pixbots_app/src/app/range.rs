//! The Test Range as a place: the garage's bot fires its real weapons at a dummy, in a world of its own. The run stands still meanwhile.

use crate::*;

/// The range while the player is on it, and what the run looked like, to be put back.
pub(crate) struct Visit {
    pub(crate) live: range::Live,
    snap: Option<pixbots_sim::Snapshot>,
    views: Vec<BotView>,
    juice: feel::Feel,
    effects: Effects,
}

impl App {
    /// The garage's TEST RANGE button: the build as it stands, saved or not.
    pub(crate) fn open_range(&mut self) {
        if self.net.range.is_some() {
            return;
        }
        let Some(s) = self.session.as_mut() else { return };
        let not_now = if s.in_drone() {
            Some("close the drone field first (B)")
        } else if self.bay.editing_slot.is_some() {
            Some("the range is for your bot, not its vehicles")
        } else {
            None
        };
        if let Some(why) = not_now {
            s.message = Some((why.to_string(), 0.0));
            return;
        }
        s.return_held_link();
        let build = s.editor.build.clone();
        // the dummy is one of the enemy designs, drawn and hit as it is in a wave
        let roster = &self.foes.roster;
        let n = roster.roles.iter().position(|r| *r == "warden").unwrap_or(0);
        let Some(body) = roster.builds.get(n) else { return };
        let role = roster.roles.get(n).copied().unwrap_or("");
        let target = pixbots_build::body_spec(body, &pixbots_build::Chassis::shaped(role_shape(role), pixbots_build::Look::Plain));
        let mut world = super::start::range_world(&self.args, &build);
        world.set_damage_cap(self.feel[menu::DAMAGE_CAP]);
        let chassis = pixbots_build::Chassis::shaped(&self.args.bot.shape, self.args.bot.look);
        let guns = if self.args.rules.packets { range::guns(&build, &chassis) } else { Vec::new() };
        self.net.range = Some(Visit {
            live: range::Live::new(world, guns, target, n as u16 + 1),
            snap: self.link.last_snap.clone(),
            views: std::mem::take(&mut self.views),
            juice: std::mem::replace(&mut self.juice, feel::Feel::with(0.0, true)),
            effects: std::mem::take(&mut self.effects),
        });
        self.flat.popup = None;
        self.flat.drawer = None;
        self.flat.drag = None;
        self.flat.layout = None;
        self.input.held = Default::default();
        println!("[range] open");
    }

    /// Back to the garage as it was.
    pub(crate) fn close_range(&mut self) {
        let Some(v) = self.net.range.take() else { return };
        let drawn = std::mem::replace(&mut self.views, v.views);
        if let Some(g) = self.gl.as_ref() {
            for old in drawn.into_iter().filter_map(|b| b.gpu) {
                g.scene.free_bot(&g.gl, old);
            }
            g.scene.set_range(None);
        }
        self.link.last_snap = v.snap;
        self.juice = v.juice;
        self.effects = v.effects;
        self.input.held = Default::default();
        if let Some(s) = self.session.as_mut().filter(|_| v.live.total > 0.0) {
            s.message = Some((format!("test range: {:.0} damage a second on the dummy", v.live.measured()), 0.0));
        }
        println!("[range] closed after {:.0} s: {:.0} damage a second on the dummy", v.live.ticks as f32 / TICK_HZ as f32, v.live.measured());
    }

    /// This frame's ticks of the range, in the run's place.
    pub(crate) fn run_range(&mut self, dt: Duration) {
        let paused = self.menu.is_some();
        let Some(v) = self.net.range.as_mut() else { return };
        self.time.acc = 0.0;
        (self.input.mouse_dx, self.input.mouse_dy) = (0.0, 0.0);
        if paused {
            return;
        }
        v.live.acc += dt.as_secs_f64().min(0.1);
        let step = 1.0 / TICK_HZ as f64;
        let mut snaps = Vec::new();
        while v.live.acc >= step {
            v.live.acc -= step;
            snaps.push(v.live.step());
        }
        let game = v.snap.as_ref().map(|s| s.game);
        for mut snap in snaps {
            self.effects.ingest(&snap);
            self.juice.ingest(&snap, &[]);
            self.juice.hitstop = 0;
            self.sounds_for(&snap);
            if let Some(g) = game {
                snap.game = g; // the run is where it was: nothing that watches its wave sees a change
            }
            self.link.last_snap = Some(snap);
        }
    }

    /// The panel as it lies on the screen now (in the HUD's own units), for drawing and for clicks.
    fn range_panel(&self) -> Option<range::Panel> {
        let (v, g) = (self.net.range.as_ref()?, self.gl.as_ref()?);
        let (w, h, _) = hud::logical_size(g.size.0 as f32, g.size.1 as f32);
        Some(range::panel(&v.live, (w, h), self.garage_point()))
    }

    pub(crate) fn show_range(&self) {
        if let (Some(p), Some(g)) = (self.range_panel(), self.gl.as_ref()) {
            g.scene.set_range(Some(p));
        }
    }

    pub(crate) fn range_act(&mut self, a: range::Act) {
        if a == range::Act::Back {
            self.close_range();
            return;
        }
        let Some(v) = self.net.range.as_mut() else { return };
        match a {
            range::Act::Toggle(i) => v.live.toggle(i),
            range::Act::Solo(i) => v.live.solo(i),
            range::Act::AllOn => v.live.all_on(),
            range::Act::Trigger => v.live.firing = !v.live.firing,
            range::Act::Reset => v.live.reset(),
            range::Act::Back => {}
        }
    }

    /// The range owns the keyboard: Esc goes back, Space is the trigger.
    pub(crate) fn range_key(&mut self, code: winit::keyboard::KeyCode) {
        use winit::keyboard::KeyCode as K;
        match code {
            K::Escape | K::Tab => self.close_range(),
            K::Space => self.range_act(range::Act::Trigger),
            _ => {}
        }
    }

    pub(crate) fn range_click(&mut self) {
        let at = self.garage_point();
        let hit = self.range_panel().and_then(|p| p.at(at));
        if let Some(a) = hit {
            self.range_act(a);
        }
    }

    /// The wheel: over the panel it scrolls the weapons, elsewhere it moves the camera.
    pub(crate) fn range_wheel(&mut self, lines: f32) {
        let at = self.garage_point();
        let over = self.range_panel().is_some_and(|p| at[0] >= p.rect[0]);
        let rows = self.gl.as_ref().map_or(1, |g| range::rows_fit(hud::logical_size(g.size.0 as f32, g.size.1 as f32).1));
        let Some(v) = self.net.range.as_mut() else { return };
        if over {
            let last = v.live.guns.len().saturating_sub(rows);
            v.live.first = if lines > 0.0 { v.live.first.saturating_sub(1) } else { (v.live.first + 1).min(last) };
        } else {
            v.live.dist = (v.live.dist * (1.0 - lines * 0.1)).clamp(25.0, 160.0);
        }
    }
}
