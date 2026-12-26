//! Opening the graphics: a window with a GL 4.2 (or 3.3) context, or a context with no window at all.

use super::Gfx;
use glow::HasContext;
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{ContextApi, ContextAttributes, ContextAttributesBuilder, GlProfile, NotCurrentGlContext, PossiblyCurrentContext, Version};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, Surface, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use std::num::NonZeroU32;
use winit::event_loop::ActiveEventLoop;
use winit::raw_window_handle::{HasWindowHandle, RawWindowHandle};
use winit::window::Window;

/// A context that is current, what it draws with, and the window it belongs to (None without one).
pub struct Opened {
    pub window: Option<(Window, Surface<WindowSurface>)>,
    pub ctx: PossiblyCurrentContext,
    pub gl: Gfx,
    /// The driver's names for the card and its version.
    pub renderer: String,
}

fn attributes(v: Version, window: Option<RawWindowHandle>) -> ContextAttributes {
    ContextAttributesBuilder::new().with_profile(GlProfile::Core).with_context_api(ContextApi::OpenGl(Some(v))).build(window)
}

fn load(display: &impl GlDisplay) -> (Gfx, String) {
    // SAFETY: the context made from this display is current on this thread, so the functions it names are real
    let gl = unsafe { glow::Context::from_loader_function_cstr(|s| display.get_proc_address(s)) };
    let gl = Gfx(gl);
    let renderer = format!("{} / {}", gl.get_parameter_string(glow::RENDERER), gl.get_parameter_string(glow::VERSION));
    (gl, renderer)
}

/// `--headless-gl`: a GL context on an EGL device with no window and no surface (Mesa's device platform: the GPU's render node, or its
/// software renderer). Frames go only to the screenshot framebuffer, so nothing appears on the desktop, and a locked screen does not
/// stall it (GL does not go through the X server). `PIXBOTS_SOFTWARE_GL=1` asks for the software renderer even when there is a GPU.
pub fn headless() -> Result<Opened, String> {
    use glutin::api::egl::{device::Device, display::Display};
    use glutin::config::ConfigSurfaceTypes;
    let devices: Vec<Device> = Device::query_devices().map_err(|e| format!("no EGL devices: {e}"))?.collect();
    // a real GPU first (it has a render node), then whatever is left (Mesa's software device)
    let (gpus, others): (Vec<&Device>, Vec<&Device>) = devices.iter().partition(|d| d.drm_render_device_node_path().is_some());
    let order = if std::env::var_os("PIXBOTS_SOFTWARE_GL").is_some() { others } else { gpus.into_iter().chain(others).collect() };
    let mut last = String::from("no EGL device");
    for dev in order {
        // SAFETY: the device comes from EGL's own list, and no native display is passed
        let Ok(display) = (unsafe { Display::with_device(dev, None) }) else { continue };
        let template = ConfigTemplateBuilder::new().with_depth_size(24).with_surface_type(ConfigSurfaceTypes::empty()).build();
        // SAFETY: the template names no native window
        let Some(config) = (unsafe { display.find_configs(template) }).ok().and_then(|mut c| c.next()) else {
            last = "no EGL config without a surface".into();
            continue;
        };
        // SAFETY: the config came from this display, and the attributes name no window
        let try_ctx = |v: Version| unsafe { display.create_context(&config, &attributes(v, None)) };
        let ctx = match try_ctx(Version::new(4, 2)).or_else(|_| try_ctx(Version::new(3, 3))) {
            Ok(c) => c,
            Err(e) => {
                last = format!("no GL 4.2/3.3 core context: {e}");
                continue;
            }
        };
        let ctx = match ctx.make_current_surfaceless() {
            Ok(c) => c,
            Err(e) => {
                last = format!("make_current_surfaceless: {e}");
                continue;
            }
        };
        let (gl, renderer) = load(&display);
        println!("[GL] headless (EGL device {}): {renderer}", dev.drm_render_device_node_path().map_or("software".to_string(), |p| p.display().to_string()));
        return Ok(Opened { window: None, ctx: PossiblyCurrentContext::Egl(ctx), gl, renderer: format!("{renderer} (headless)") });
    }
    Err(format!("--headless-gl: {last} (this driver cannot render without a window; run without --headless-gl)"))
}

/// The game's window.
pub fn open(el: &ActiveEventLoop, size: (u32, u32), vsync: bool) -> Result<Opened, String> {
    let attrs = Window::default_attributes().with_title("Pixbots").with_inner_size(winit::dpi::PhysicalSize::new(size.0, size.1));
    let builder = DisplayBuilder::new().with_window_attributes(Some(attrs));
    let (window, config) = builder
        .build(el, ConfigTemplateBuilder::new().with_depth_size(24), |mut configs| configs.next().expect("glutin only asks when there is a config"))
        .map_err(|e| format!("display build failed: {e}"))?;
    let window = window.ok_or("no window created")?;
    let raw = window.window_handle().ok().map(|h| h.as_raw());
    let display = config.display();
    // SAFETY: the window behind the handle is alive (it is returned beside the context)
    let try_ctx = |v: Version| unsafe { display.create_context(&config, &attributes(v, raw)) };
    let ctx = try_ctx(Version::new(4, 2)).or_else(|_| try_ctx(Version::new(3, 3))).map_err(|e| format!("no GL 4.2/3.3 core context: {e}"))?;
    let surf_attrs = window.build_surface_attributes(Default::default()).map_err(|e| format!("surface attrs: {e}"))?;
    // SAFETY: as above, the window is alive and returned beside its surface
    let surface = unsafe { display.create_window_surface(&config, &surf_attrs) }.map_err(|e| format!("surface: {e}"))?;
    let ctx = ctx.make_current(&surface).map_err(|e| format!("make_current: {e}"))?;
    let _ = surface.set_swap_interval(&ctx, if vsync { SwapInterval::Wait(NonZeroU32::MIN) } else { SwapInterval::DontWait });
    let (gl, renderer) = load(&display);
    let known = ["GL_ARB_buffer_storage", "GL_ARB_timer_query", "GL_ARB_base_instance", "GL_ARB_multi_draw_indirect"];
    let has: Vec<&str> = known.into_iter().filter(|e| gl.0.supported_extensions().contains(*e)).collect();
    println!("[GL] renderer: {renderer} | extensions: {}", has.join(","));
    Ok(Opened { window: Some((window, surface)), ctx, gl, renderer })
}
