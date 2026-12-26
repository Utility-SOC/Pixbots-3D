//! Screenshots that say what they show: when a shot is due (`--shot-at`, game time), the stamp line written beside every picture, and reading
//! the offscreen picture. Used by `--shot`, `--burst` and the scenario scripts.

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

/// The offscreen picture as a binary PPM (rows flipped to top-down).
/// The framebuffer's pixels as RGBA, bottom row first: an offscreen target's colour attachment, or the window's back buffer (`fbo` None,
/// read before the swap).
pub(crate) fn read_rgba(gl: &glow::Context, fbo: Option<glow::Framebuffer>, size: (u32, u32)) -> Vec<u8> {
    use glow::HasContext;
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut px = vec![0u8; w * h * 4];
    unsafe {
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, fbo);
        gl.read_buffer(if fbo.is_some() { glow::COLOR_ATTACHMENT0 } else { glow::BACK });
        gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, None);
    }
    px
}

pub(crate) fn read_ppm(gl: &glow::Context, fbo: Option<glow::Framebuffer>, size: (u32, u32)) -> Vec<u8> {
    use glow::HasContext;
    let (w, h) = (size.0 as usize, size.1 as usize);
    let mut px = vec![0u8; w * h * 4];
    unsafe {
        gl.pixel_store_i32(glow::PACK_ALIGNMENT, 1);
        gl.bind_framebuffer(glow::READ_FRAMEBUFFER, fbo);
        gl.read_buffer(glow::COLOR_ATTACHMENT0);
        gl.read_pixels(0, 0, w as i32, h as i32, glow::RGBA, glow::UNSIGNED_BYTE, glow::PixelPackData::Slice(Some(&mut px)));
    }
    let mut out = format!("P6\n{w} {h}\n255\n").into_bytes();
    for y in (0..h).rev() {
        for x in 0..w {
            let i = (y * w + x) * 4;
            out.extend_from_slice(&px[i..i + 3]);
        }
    }
    out
}
