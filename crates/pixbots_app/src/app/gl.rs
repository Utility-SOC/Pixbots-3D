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

    /// `--headless-gl`: a GL context on an EGL device with no window and no surface (Mesa's device platform: the GPU's render node, or its
    /// software renderer). Frames go only to the screenshot framebuffer, so nothing appears on the desktop, and a locked screen does not
    /// stall it (GL does not go through the X server).
    fn create_gl_headless(&mut self) -> Result<GlState, String> {
        use glutin::api::egl;
        use glutin::config::ConfigSurfaceTypes;
        use glutin::prelude::*;
        let devices: Vec<egl::device::Device> = egl::device::Device::query_devices().map_err(|e| format!("no EGL devices: {e}"))?.collect();
        // a real GPU first (it has a render node), then whatever is left (Mesa's software device)
        let mut order: Vec<&egl::device::Device> = devices.iter().filter(|d| d.drm_render_device_node_path().is_some()).collect();
        order.extend(devices.iter().filter(|d| d.drm_render_device_node_path().is_none()));
        let mut last = String::from("no EGL device");
        for dev in order {
            let Ok(display) = (unsafe { egl::display::Display::with_device(dev, None) }) else { continue };
            let template = ConfigTemplateBuilder::new().with_depth_size(24).with_surface_type(ConfigSurfaceTypes::empty()).build();
            let Some(config) = (unsafe { display.find_configs(template) }).ok().and_then(|mut c| c.next()) else {
                last = "no EGL config without a surface".into();
                continue;
            };
            let try_ctx = |v: Version| {
                let a = ContextAttributesBuilder::new().with_profile(GlProfile::Core).with_context_api(ContextApi::OpenGl(Some(v))).build(None);
                unsafe { display.create_context(&config, &a) }
            };
            let not_current = match try_ctx(Version::new(4, 2)).or_else(|_| try_ctx(Version::new(3, 3))) {
                Ok(c) => c,
                Err(e) => {
                    last = format!("no GL 4.2/3.3 core context: {e}");
                    continue;
                }
            };
            let ctx = match not_current.make_current_surfaceless() {
                Ok(c) => c,
                Err(e) => {
                    last = format!("make_current_surfaceless: {e}");
                    continue;
                }
            };
            let gl = unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) };
            let (renderer, version) = unsafe { (gl.get_parameter_string(glow::RENDERER), gl.get_parameter_string(glow::VERSION)) };
            println!(
                "[GL] headless (EGL device {}): renderer: {renderer} | version: {version}",
                dev.drm_render_device_node_path().map_or("software".to_string(), |p| p.display().to_string())
            );
            let mut scene = Renderer::new(&gl)?;
            let (theme, room) = self.look();
            scene.set_look(theme, room);
            scene.set_samples(if self.feel[menu::SMOOTH] { self.args.gfx.samples } else { 1 });
            scene.set_post(self.args.gfx.post && self.feel[4], self.args.gfx.tilt, self.args.gfx.bloom);
            scene.set_bases([self.feel[5], self.feel[6], self.feel[7]]);
            if let Some(b) = &self.build {
                scene.eye_local = pixbots_build::bot_eye(b, &pixbots_build::Chassis::shaped(&self.args.bot.shape, self.args.bot.look));
                println!("[build] '{}' parts={} tiles={}", b.name, b.parts.len(), b.tile_count());
            }
            let (w, h) = self.args.gfx.size;
            unsafe { gl.viewport(0, 0, w as i32, h as i32) };
            return Ok(GlState {
                window: None,
                surface: None,
                ctx: PossiblyCurrentContext::Egl(ctx),
                gl,
                renderer: format!("{renderer} / {version} (headless)"),
                scene,
                size: (w, h),
            });
        }
        Err(format!("--headless-gl: {last} (this driver cannot render without a window; run without --headless-gl)"))
    }

    pub(crate) fn create_gl(&mut self, el: &ActiveEventLoop) -> Result<GlState, String> {
        if self.args.gfx.headless_gl {
            if self.args.shots.shot.is_none() {
                return Err("--headless-gl draws only into the screenshot framebuffer: add --shot FILE.ppm (or use tools/capture.sh)".into());
            }
            return self.create_gl_headless();
        }
        let attrs =
            Window::default_attributes().with_title("Pixbots").with_inner_size(winit::dpi::PhysicalSize::new(self.args.gfx.size.0, self.args.gfx.size.1));
        let template = ConfigTemplateBuilder::new().with_depth_size(24);
        let builder = DisplayBuilder::new().with_window_attributes(Some(attrs));
        let (window, config) =
            builder.build(el, template, |mut configs| configs.next().expect("no GL config")).map_err(|e| format!("display build failed: {e}"))?;
        let window = window.ok_or("no window created")?;
        let raw = window.window_handle().ok().map(|h| h.as_raw());
        let display = config.display();
        let try_ctx = |v: Version| {
            let a = ContextAttributesBuilder::new().with_profile(GlProfile::Core).with_context_api(ContextApi::OpenGl(Some(v))).build(raw);
            unsafe { display.create_context(&config, &a) }
        };
        let not_current = try_ctx(Version::new(4, 2)).or_else(|_| try_ctx(Version::new(3, 3))).map_err(|e| format!("no GL 4.2/3.3 core context: {e}"))?;
        let surf_attrs = window.build_surface_attributes(Default::default()).map_err(|e| format!("surface attrs: {e}"))?;
        let surface = unsafe { display.create_window_surface(&config, &surf_attrs) }.map_err(|e| format!("surface: {e}"))?;
        let ctx = not_current.make_current(&surface).map_err(|e| format!("make_current: {e}"))?;
        let gl = unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) };
        let interval = if self.args.gfx.vsync { SwapInterval::Wait(NonZeroU32::new(1).unwrap()) } else { SwapInterval::DontWait };
        let _ = surface.set_swap_interval(&ctx, interval);
        let (renderer, version) = unsafe { (gl.get_parameter_string(glow::RENDERER), gl.get_parameter_string(glow::VERSION)) };
        let exts: Vec<&str> = ["GL_ARB_buffer_storage", "GL_ARB_timer_query", "GL_ARB_base_instance", "GL_ARB_multi_draw_indirect"]
            .into_iter()
            .filter(|e| gl.supported_extensions().contains(*e))
            .collect();
        println!("[GL] renderer: {renderer} | version: {version} | extensions: {}", exts.join(","));
        let mut scene = Renderer::new(&gl)?;
        let (theme, room) = self.look();
        scene.set_look(theme, room);
        scene.set_samples(if self.feel[menu::SMOOTH] { self.args.gfx.samples } else { 1 });
        scene.set_post(self.args.gfx.post && self.feel[4], self.args.gfx.tilt, self.args.gfx.bloom);
        scene.set_bases([self.feel[5], self.feel[6], self.feel[7]]);
        if let Some(b) = &self.build {
            scene.eye_local = pixbots_build::bot_eye(b, &pixbots_build::Chassis::shaped(&self.args.bot.shape, self.args.bot.look));
        }
        if let Some(b) = &self.build {
            println!("[build] '{}' parts={} tiles={}", b.name, b.parts.len(), b.tile_count());
        }
        let sz = window.inner_size();
        unsafe { gl.viewport(0, 0, sz.width as i32, sz.height as i32) };
        Ok(GlState { window: Some(window), surface: Some(surface), ctx, gl, renderer: format!("{renderer} / {version}"), scene, size: (sz.width, sz.height) })
    }
}
