//! Screenshots that say what they show: when a shot is due (`--shot-at`, game time), the stamp line written beside every picture, and reading
//! the offscreen picture. Used by `--shot`, `--burst` and the scenario scripts.

use crate::gfx::Gfx;

impl crate::App {
    /// Seconds since launch: real ones, or footage time with `--fixed-fps`, so the same run always takes its pictures on the same frames.
    pub(crate) fn since_start(&self) -> f32 {
        if self.args.gfx.fixed_fps.is_some() {
            self.time.clock
        } else {
            self.time.started.elapsed().as_secs_f32()
        }
    }

    /// Game time since launch, in seconds (it stands still while the game is paused).
    pub(crate) fn sim_seconds(&self) -> f32 {
        self.link.last_snap.as_ref().map_or(0.0, |s| s.tick as f32 / pixbots_sim::TICK_HZ as f32)
    }

    /// Is the screenshot due? About 0.6 s after launch, or with `--shot-at S` once S seconds of game time have run. If game time stands still
    /// (a pause, the garage, a cutscene) the shot is taken anyway after 3 S + 30 s of real time, and the stamp says so.
    pub(crate) fn shot_ready(&self) -> bool {
        let real = self.since_start();
        if real <= 0.6 {
            return false;
        }
        let Some(at) = self.args.shots.shot_at else { return true };
        if self.sim_seconds() >= at {
            return true;
        }
        if real > at * 3.0 + 30.0 {
            if !self.shoot.shot_late.replace(true) {
                eprintln!("[shot] game time stood still at {:.1} s (asked for {at} s): taking the shot now", self.sim_seconds());
            }
            return true;
        }
        false
    }

    /// One line saying what a screenshot shows: printed, and written to `stamp_file` (appended for the later frames of a burst), so a
    /// picture never has to be guessed at.
    pub(crate) fn stamp_shot(&self, file: &str, stamp_file: &str, append: bool) {
        let g = self.link.last_snap.as_ref().map(|s| s.game);
        let line = format!(
            "{file}: game {:.2} s, real {:.1} s, wave {}, {}, table {}{}{}{}{}",
            self.sim_seconds(),
            self.since_start(),
            g.map_or(0, |g| g.wave),
            g.map_or("no game".to_string(), |g| format!("{:?}", g.phase).to_lowercase()),
            self.world.table_family().id(),
            if self.in_garage() { ", garage" } else { "" },
            if self.story.cutscene.is_some() { ", cutscene" } else { "" },
            if self.cup.run.is_some() { ", tournament" } else { "" },
            if self.shoot.shot_late.get() { ", LATE: game time stood still" } else { "" },
        );
        println!("[shot] {line}");
        use std::io::Write;
        let f = if append { std::fs::OpenOptions::new().create(true).append(true).open(stamp_file) } else { std::fs::File::create(stamp_file) };
        if let Ok(mut f) = f {
            let _ = writeln!(f, "{line}");
        }
    }
}

/// The framebuffer's pixels as RGBA, bottom row first: an offscreen target's colour attachment, or the window's back buffer (`fbo` None,
/// read before the swap).
pub(crate) fn read_rgba(gl: &Gfx, fbo: Option<glow::Framebuffer>, size: (u32, u32)) -> Vec<u8> {
    gl.bind_framebuffer(glow::READ_FRAMEBUFFER, fbo);
    gl.read_buffer(if fbo.is_some() { glow::COLOR_ATTACHMENT0 } else { glow::BACK });
    let px = gl.read_rgba(size.0, size.1);
    gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
    px
}

/// The offscreen picture as a binary PPM (rows flipped to top-down).
pub(crate) fn read_ppm(gl: &Gfx, fbo: Option<glow::Framebuffer>, size: (u32, u32)) -> Vec<u8> {
    let px = read_rgba(gl, fbo, size);
    let mut out = format!("P6\n{} {}\n255\n", size.0, size.1).into_bytes();
    for row in px.chunks_exact((size.0 as usize * 4).max(4)).rev() {
        out.extend(row.chunks_exact(4).flat_map(|p| [p[0], p[1], p[2]]));
    }
    out
}

/// An offscreen target for screenshots, so they do not depend on the window being visible or uncovered.
pub(crate) fn picture_target(gl: &Gfx, size: (u32, u32)) -> Result<glow::Framebuffer, String> {
    let (w, h) = (size.0 as i32, size.1 as i32);
    let tex = gl.create_texture()?;
    gl.bind_texture(glow::TEXTURE_2D, Some(tex));
    gl.texture_storage(w, h, glow::RGBA8, glow::RGBA, glow::UNSIGNED_BYTE);
    gl.tex_parameter_i32(glow::TEXTURE_2D, glow::TEXTURE_MIN_FILTER, glow::NEAREST as i32);
    let depth = gl.create_renderbuffer()?;
    gl.bind_renderbuffer(glow::RENDERBUFFER, Some(depth));
    gl.renderbuffer_storage(glow::RENDERBUFFER, glow::DEPTH_COMPONENT24, w, h);
    let fbo = gl.create_framebuffer()?;
    gl.bind_framebuffer(glow::FRAMEBUFFER, Some(fbo));
    gl.framebuffer_texture_2d(glow::FRAMEBUFFER, glow::COLOR_ATTACHMENT0, glow::TEXTURE_2D, Some(tex), 0);
    gl.framebuffer_renderbuffer(glow::FRAMEBUFFER, glow::DEPTH_ATTACHMENT, glow::RENDERBUFFER, Some(depth));
    Ok(fbo)
}
