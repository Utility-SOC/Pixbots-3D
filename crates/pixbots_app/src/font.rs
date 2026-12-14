//! The letters the game's stroke font does not have, from GNU Unifont (`assets/unifont/`, SIL OFL 1.1): a 16-pixel bitmap of every character in
//! the basic plane, 8 pixels wide for most scripts and 16 for Chinese, Japanese and Korean.

use std::collections::HashMap;
use std::io::Read;
use std::sync::OnceLock;

const PACKED: &[u8] = include_bytes!("../assets/unifont/unifont.hex.gz");

pub struct Glyph {
    /// 8 or 16.
    pub width: u8,
    /// Sixteen rows from the top; bit 15 is the leftmost pixel.
    pub rows: [u16; 16],
}

fn table() -> &'static HashMap<u32, Glyph> {
    static T: OnceLock<HashMap<u32, Glyph>> = OnceLock::new();
    T.get_or_init(|| {
        let mut text = String::new();
        if flate2::read::GzDecoder::new(PACKED).read_to_string(&mut text).is_err() {
            return HashMap::new();
        }
        text.lines()
            .filter_map(|line| {
                let (code, hex) = line.split_once(':')?;
                let code = u32::from_str_radix(code, 16).ok()?;
                let digits = match hex.len() {
                    32 => 2,
                    64 => 4,
                    _ => return None,
                };
                let mut rows = [0u16; 16];
                for (i, row) in rows.iter_mut().enumerate() {
                    let v = u16::from_str_radix(hex.get(i * digits..(i + 1) * digits)?, 16).ok()?;
                    *row = if digits == 2 { v << 8 } else { v };
                }
                Some((code, Glyph { width: (digits * 4) as u8, rows }))
            })
            .collect()
    })
}

pub fn glyph(c: char) -> Option<&'static Glyph> {
    table().get(&(c as u32))
}
