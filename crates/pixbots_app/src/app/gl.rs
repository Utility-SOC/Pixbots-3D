//! Making the window's (or the windowless) OpenGL context.

use crate::*;

impl App {
    /// Borderless fullscreen on the current screen, or back to a window; the choice is kept in `<data>/fullscreen.txt`.
    pub(crate) fn toggle_fullscreen(&mut self) {
        let Some(g) = &self.gl else { return };
        let Some(win) = &g.window else { return };
        let on = win.fullscreen().is_none();
        win.set_fullscreen(on.then_some(winit::window::Fullscreen::Borderless(None)));
        self.input.captured_at = Some(Instant::now()); // the switch can echo a focus loss: do not let it drop the mouse
        if let Some(d) = warroom::data_dir() {
            let _ = std::fs::create_dir_all(&d);
            let _ = std::fs::write(d.join("fullscreen.txt"), if on { "1\n" } else { "0\n" });
        }
        println!("[window] fullscreen {}", if on { "on" } else { "off" });
    }

    /// Grab and hide the OS cursor (the reticle is the only cursor while playing), or release it. X11 has no relative "locked" grab, so
    /// fall back to confining the cursor to the window; mouse motion comes from raw device deltas either way.
    pub(crate) fn set_capture(&mut self, on: bool) {
        let Some(win) = self.gl.as_ref().and_then(|g| g.window.as_ref()) else { return };
        if on {
            let res = win.set_cursor_grab(CursorGrabMode::Locked).or_else(|_| win.set_cursor_grab(CursorGrabMode::Confined));
            win.set_cursor_visible(false);
            self.input.captured = res.is_ok();
            self.input.captured_at = Some(Instant::now());
            println!("[mouse] captured: {}", if res.is_ok() { "yes" } else { "no (grab refused; cursor hidden only)" });
        } else {
            let _ = win.set_cursor_grab(CursorGrabMode::None);
            win.set_cursor_visible(true);
            self.input.captured = false;
            println!("[mouse] released");
        }
    }

    pub(crate) fn create_gl(&mut self, el: &ActiveEventLoop) -> Result<GlState, String> {
        let gfx = &self.args.gfx;
        let gfx::window::Opened { window, ctx, gl, renderer } = if gfx.headless_gl {
            if self.args.shots.shot.is_none() {
                return Err("--headless-gl draws only into the screenshot framebuffer: add --shot FILE.ppm (or use tools/capture.sh)".into());
            }
            gfx::window::headless()?
        } else {
            gfx::window::open(el, gfx.size, gfx.vsync)?
        };
        let mut scene = Renderer::new(&gl)?;
        let (theme, room) = self.look();
        scene.set_look(theme, room);
        scene.set_samples(if self.feel[menu::SMOOTH] { gfx.samples } else { 1 });
        scene.set_post(gfx.post && self.feel[4], gfx.tilt, gfx.bloom);
        scene.set_bases([self.feel[5], self.feel[6], self.feel[7]]);
        if let Some(b) = &self.build {
            scene.eye_local = pixbots_build::bot_eye(b, &pixbots_build::Chassis::shaped(&self.args.bot.shape, self.args.bot.look));
            println!("[build] '{}' parts={} tiles={}", b.name, b.parts.len(), b.tile_count());
        }
        let size = window.as_ref().map_or(gfx.size, |(w, _)| (w.inner_size().width, w.inner_size().height));
        gl.viewport(0, 0, size.0 as i32, size.1 as i32);
        let (window, surface) = window.unzip();
        Ok(GlState { window, surface, ctx, gl, renderer, scene, size })
    }
}
