//! Photo mode (the feature table: "screenshots on social media sell games", Tiny Glade): the game stands still, the HUD goes, and a camera
//! orbits the player's bot. The mouse swings it, the wheel (or W and S) brings it in and out, Q and E raise and lower it, A and D step round,
//! T cycles the tilt-shift, Enter saves a PNG (without the hint line) to `~/Pictures/Pixbots`, and F9 or Esc goes back to the game.
//! This file is the state, the controls and the file naming; `main.rs` feeds it input, draws its view and writes the picture.

use std::path::PathBuf;
use winit::keyboard::KeyCode;

/// The tilt-shift strengths T cycles through (0 is a plain picture).
pub const TILTS: [f32; 4] = [0.0, 0.4, 0.75, 1.0];
pub const MIN_DIST: f32 = 8.0;
pub const MAX_DIST: f32 = 160.0;
pub const MIN_PITCH: f32 = -0.05;
pub const MAX_PITCH: f32 = 1.35;
/// Seconds the "SAVED" note stays up.
pub const NOTE_SECONDS: f32 = 3.0;

#[derive(Clone, Debug, PartialEq)]
pub struct Photo {
    pub yaw: f32,
    pub pitch: f32,
    pub dist: f32,
    /// Index into `TILTS`.
    pub tilt: usize,
    /// A picture is wanted: the next frame is drawn without the hint and saved.
    pub want: bool,
    /// What the last save said, and how long it has been up.
    pub note: Option<(String, f32)>,
}

/// What a key did that the game has to act on.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    Nothing,
    Exit,
}

impl Photo {
    /// Start on the bot's front three-quarter view (`bot_yaw` is its legs' heading; checked on screen, as the title screen's camera).
    pub fn new(bot_yaw: f32, tilt: f32) -> Photo {
        let tilt = TILTS.iter().enumerate().min_by(|a, b| (a.1 - tilt).abs().total_cmp(&(b.1 - tilt).abs())).map_or(2, |(i, _)| i);
        Photo { yaw: bot_yaw + 0.6, pitch: 0.18, dist: 30.0, tilt, want: false, note: None }
    }

    pub fn tilt_strength(&self) -> f32 {
        TILTS[self.tilt.min(TILTS.len() - 1)]
    }

    /// The mouse swings the camera round and up and down.
    pub fn mouse(&mut self, dx: f32, dy: f32) {
        self.yaw += dx * 0.005;
        self.pitch = (self.pitch + dy * 0.004).clamp(MIN_PITCH, MAX_PITCH);
    }

    /// The wheel brings it in (positive) and out.
    pub fn wheel(&mut self, lines: f32) {
        self.dist = (self.dist * 0.88f32.powf(lines)).clamp(MIN_DIST, MAX_DIST);
    }

    pub fn key(&mut self, code: KeyCode) -> Key {
        match code {
            KeyCode::F9 | KeyCode::Escape => return Key::Exit,
            KeyCode::KeyW => self.wheel(1.0),
            KeyCode::KeyS => self.wheel(-1.0),
            KeyCode::KeyA => self.yaw -= 0.15,
            KeyCode::KeyD => self.yaw += 0.15,
            KeyCode::KeyQ => self.pitch = (self.pitch + 0.08).clamp(MIN_PITCH, MAX_PITCH),
            KeyCode::KeyE => self.pitch = (self.pitch - 0.08).clamp(MIN_PITCH, MAX_PITCH),
            KeyCode::KeyT => self.tilt = (self.tilt + 1) % TILTS.len(),
            KeyCode::Enter | KeyCode::Space => self.want = true,
            _ => {}
        }
        Key::Nothing
    }

    pub fn frame(&mut self, dt: f32) {
        if let Some((_, age)) = self.note.as_mut() {
            *age += dt;
        }
        if self.note.as_ref().is_some_and(|(_, a)| *a > NOTE_SECONDS) {
            self.note = None;
        }
    }

    /// The line along the bottom of the screen (never in the picture).
    pub fn hint(&self) -> String {
        match &self.note {
            Some((n, _)) => n.clone(),
            None => {
                format!("PHOTO MODE   MOUSE ORBIT   WHEEL OR W S ZOOM   Q E HEIGHT   T TILT-SHIFT {:.0}%   ENTER SAVE   F9 BACK", self.tilt_strength() * 100.0)
            }
        }
    }
}

/// Where pictures go: `~/Pictures/Pixbots`, or the game's data folder when it runs on a throwaway one (tests and scripted runs never
/// write into the player's Pictures).
pub fn photo_dir() -> Option<PathBuf> {
    if std::env::var_os("PIXBOTS3D_DATA").is_some() {
        return crate::warroom::data_dir().map(|d| d.join("photos"));
    }
    let home = if cfg!(windows) { std::env::var_os("USERPROFILE") } else { std::env::var_os("HOME") };
    home.map(|h| PathBuf::from(h).join("Pictures").join("Pixbots"))
}

/// A picture's file name from the time (seconds since 1970, UTC): `pixbots_YYYYMMDD_HHMMSS.png`.
pub fn photo_name(unix: u64) -> String {
    let (days, secs) = ((unix / 86_400) as i64, unix % 86_400);
    // days since 1970-01-01 to a civil date (Howard Hinnant's algorithm)
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let y = yoe + era * 400 + if m <= 2 { 1 } else { 0 };
    format!("pixbots_{y:04}{m:02}{d:02}_{:02}{:02}{:02}.png", secs / 3600, secs / 60 % 60, secs % 60)
}

/// A PNG of an RGBA framebuffer read bottom row first (as OpenGL reads it).
pub fn encode_png(w: u32, h: u32, rgba_bottom_up: &[u8]) -> Result<Vec<u8>, String> {
    let row = w as usize * 4;
    if rgba_bottom_up.len() < row * h as usize {
        return Err("short framebuffer".into());
    }
    let mut out = Vec::new();
    {
        let mut enc = png::Encoder::new(&mut out, w, h);
        enc.set_color(png::ColorType::Rgb);
        enc.set_depth(png::BitDepth::Eight);
        let mut wr = enc.write_header().map_err(|e| e.to_string())?;
        let mut rgb = Vec::with_capacity(w as usize * h as usize * 3);
        for y in (0..h as usize).rev() {
            for px in rgba_bottom_up[y * row..(y + 1) * row].chunks_exact(4) {
                rgb.extend_from_slice(&px[..3]);
            }
        }
        wr.write_image_data(&rgb).map_err(|e| e.to_string())?;
    }
    Ok(out)
}

/// Save a picture into `dir` (made if missing) under a name from the time, never over an existing file. Returns the path.
pub fn save(dir: &std::path::Path, unix: u64, png: &[u8]) -> Result<PathBuf, String> {
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let base = photo_name(unix);
    let mut path = dir.join(&base);
    let mut n = 2;
    while path.exists() {
        path = dir.join(base.replace(".png", &format!("_{n}.png")));
        n += 1;
    }
    std::fs::write(&path, png).map_err(|e| e.to_string())?;
    Ok(path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_come_from_the_date_and_time() {
        assert_eq!(photo_name(0), "pixbots_19700101_000000.png");
        assert_eq!(photo_name(1_795_651_200 + 3600 * 13 + 61), "pixbots_20261126_130101.png");
        assert_eq!(photo_name(951_782_400), "pixbots_20000229_000000.png", "a leap day");
    }

    #[test]
    fn the_controls_stay_in_range_and_t_cycles() {
        let mut p = Photo::new(0.0, 0.7);
        assert_eq!(p.tilt_strength(), 0.75, "starts at the game's own tilt");
        for _ in 0..40 {
            p.wheel(3.0);
            p.mouse(0.0, 500.0);
        }
        assert_eq!(p.dist, MIN_DIST);
        assert_eq!(p.pitch, MAX_PITCH);
        p.key(KeyCode::KeyT);
        assert_eq!(p.tilt_strength(), 1.0);
        p.key(KeyCode::KeyT);
        assert_eq!(p.tilt_strength(), 0.0);
        assert!(!p.want);
        assert_eq!(p.key(KeyCode::Enter), Key::Nothing);
        assert!(p.want);
        assert_eq!(p.key(KeyCode::F9), Key::Exit);
        assert_eq!(p.key(KeyCode::Escape), Key::Exit);
    }

    #[test]
    fn a_png_round_trips_and_is_the_right_way_up() {
        // 2 x 2, bottom row red, top row blue (as OpenGL hands it over)
        let px = [255, 0, 0, 255, 255, 0, 0, 255, 0, 0, 255, 255, 0, 0, 255, 255];
        let data = encode_png(2, 2, &px).unwrap();
        let dec = png::Decoder::new(std::io::Cursor::new(data));
        let mut r = dec.read_info().unwrap();
        let mut buf = vec![0; r.output_buffer_size().unwrap()];
        let info = r.next_frame(&mut buf).unwrap();
        assert_eq!((info.width, info.height), (2, 2));
        assert_eq!(&buf[..3], &[0, 0, 255], "the top row comes first in the file");
        assert_eq!(&buf[6..9], &[255, 0, 0]);
    }

    #[test]
    fn saving_never_overwrites() {
        let dir = std::env::temp_dir().join(format!("pixbots_photo_test_{}", std::process::id()));
        let a = save(&dir, 100, b"one").unwrap();
        let b = save(&dir, 100, b"two").unwrap();
        assert_ne!(a, b);
        assert_eq!(std::fs::read(&a).unwrap(), b"one");
        let _ = std::fs::remove_dir_all(&dir);
    }
}
