//! The scrolling ad boards on the table wall (story, later waves): a 5x7 LED font laid out as lit pixel quads along a tape. The tape is
//! built once per text; the renderer slides copies of it along each wall side and clips them to the board, so nothing is rebuilt per frame.

use pixbots_build::Vertex;

/// 5x7 rows (bit 4 = left) for A-Z, 0-9 and a few marks; None for anything else (drawn as a gap).
fn glyph(c: char) -> Option<[u8; 7]> {
    Some(match c {
        'A' => [0b01110, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'B' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10001, 0b10001, 0b11110],
        'C' => [0b01110, 0b10001, 0b10000, 0b10000, 0b10000, 0b10001, 0b01110],
        'D' => [0b11110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b11110],
        'E' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b11111],
        'F' => [0b11111, 0b10000, 0b10000, 0b11110, 0b10000, 0b10000, 0b10000],
        'G' => [0b01110, 0b10001, 0b10000, 0b10111, 0b10001, 0b10001, 0b01111],
        'H' => [0b10001, 0b10001, 0b10001, 0b11111, 0b10001, 0b10001, 0b10001],
        'I' => [0b01110, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        'J' => [0b00111, 0b00010, 0b00010, 0b00010, 0b00010, 0b10010, 0b01100],
        'K' => [0b10001, 0b10010, 0b10100, 0b11000, 0b10100, 0b10010, 0b10001],
        'L' => [0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b10000, 0b11111],
        'M' => [0b10001, 0b11011, 0b10101, 0b10101, 0b10001, 0b10001, 0b10001],
        'N' => [0b10001, 0b11001, 0b10101, 0b10011, 0b10001, 0b10001, 0b10001],
        'O' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'P' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10000, 0b10000, 0b10000],
        'Q' => [0b01110, 0b10001, 0b10001, 0b10001, 0b10101, 0b10010, 0b01101],
        'R' => [0b11110, 0b10001, 0b10001, 0b11110, 0b10100, 0b10010, 0b10001],
        'S' => [0b01111, 0b10000, 0b10000, 0b01110, 0b00001, 0b00001, 0b11110],
        'T' => [0b11111, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0b00100],
        'U' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01110],
        'V' => [0b10001, 0b10001, 0b10001, 0b10001, 0b10001, 0b01010, 0b00100],
        'W' => [0b10001, 0b10001, 0b10001, 0b10101, 0b10101, 0b11011, 0b10001],
        'X' => [0b10001, 0b10001, 0b01010, 0b00100, 0b01010, 0b10001, 0b10001],
        'Y' => [0b10001, 0b10001, 0b01010, 0b00100, 0b00100, 0b00100, 0b00100],
        'Z' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b10000, 0b11111],
        '0' => [0b01110, 0b10001, 0b10011, 0b10101, 0b11001, 0b10001, 0b01110],
        '1' => [0b00100, 0b01100, 0b00100, 0b00100, 0b00100, 0b00100, 0b01110],
        '2' => [0b01110, 0b10001, 0b00001, 0b00010, 0b00100, 0b01000, 0b11111],
        '3' => [0b11110, 0b00001, 0b00001, 0b01110, 0b00001, 0b00001, 0b11110],
        '4' => [0b00010, 0b00110, 0b01010, 0b10010, 0b11111, 0b00010, 0b00010],
        '5' => [0b11111, 0b10000, 0b11110, 0b00001, 0b00001, 0b10001, 0b01110],
        '6' => [0b00110, 0b01000, 0b10000, 0b11110, 0b10001, 0b10001, 0b01110],
        '7' => [0b11111, 0b00001, 0b00010, 0b00100, 0b01000, 0b01000, 0b01000],
        '8' => [0b01110, 0b10001, 0b10001, 0b01110, 0b10001, 0b10001, 0b01110],
        '9' => [0b01110, 0b10001, 0b10001, 0b01111, 0b00001, 0b00010, 0b01100],
        '.' => [0, 0, 0, 0, 0, 0, 0b00100],
        ',' => [0, 0, 0, 0, 0, 0b00100, 0b01000],
        '!' => [0b00100, 0b00100, 0b00100, 0b00100, 0b00100, 0, 0b00100],
        '-' => [0, 0, 0, 0b11111, 0, 0, 0],
        ':' => [0, 0b00100, 0, 0, 0b00100, 0, 0],
        '\'' => [0b00100, 0b00100, 0, 0, 0, 0, 0],
        _ => return None,
    })
}

/// Letters advance 6 pixels, a space 4.
fn advance(c: char) -> f32 {
    if c == ' ' {
        4.0
    } else {
        6.0
    }
}

/// The tape for some text segments, each in its own colour: lit pixel quads in a local frame (x along the tape from 0, y up from 0, facing
/// +z), `px` metres per pixel. Returns the vertices and the tape length. Colours above 1.0 glow (scenery kind 4).
pub fn build_tape(segments: &[(String, [f32; 3])], px: f32) -> (Vec<Vertex>, f32) {
    let mut v = Vec::new();
    let mut x = 0.0f32;
    let quad = |v: &mut Vec<Vertex>, x0: f32, y0: f32, col: [f32; 3]| {
        let s = px * 0.86;
        let (a, b, c, d) = ([x0, y0, 0.0], [x0 + s, y0, 0.0], [x0 + s, y0 + s, 0.0], [x0, y0 + s, 0.0]);
        for p in [a, b, c, a, c, d] {
            v.push(Vertex { pos: p, normal: [0.0, 0.0, 1.0], color: col });
        }
    };
    for (text, col) in segments {
        let glow = [col[0] * 1.5 + 0.2, col[1] * 1.5 + 0.2, col[2] * 1.5 + 0.2];
        for c in text.chars().chain(std::iter::once(' ')) {
            if let Some(rows) = glyph(c.to_ascii_uppercase()) {
                for (r, bits) in rows.iter().enumerate() {
                    for k in 0..5 {
                        if bits >> (4 - k) & 1 == 1 {
                            quad(&mut v, x + k as f32 * px, (6 - r) as f32 * px, glow);
                        }
                    }
                }
            }
            x += advance(c) * px;
        }
        x += 8.0 * px; // a gap between segments
    }
    (v, x)
}

/// Segments for the story's lines at a wave: each maker name in its colour, the league notices in warm white.
pub fn segments_for(lines: &[String]) -> Vec<(String, [f32; 3])> {
    lines
        .iter()
        .map(|l| {
            let col = crate::scenery::BRANDS.iter().find(|b| b.0.to_ascii_uppercase() == l.to_ascii_uppercase()).map_or([0.95, 0.85, 0.55], |b| b.1);
            (l.clone(), col)
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_character_the_story_uses_has_a_glyph_and_a_tape_is_finite_and_triangle_aligned() {
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789.,!-:'".chars() {
            assert!(glyph(c).is_some(), "{c}");
        }
        let (v, len) = build_tape(&segments_for(&["STAY INSIDE. STAY CHEERFUL.".to_string(), "FARSIGHT OPTICS".to_string()]), 1.0);
        assert!(!v.is_empty() && v.len() % 6 == 0 && len > 100.0);
        assert!(v.iter().all(|p| p.pos.iter().all(|c| c.is_finite()) && p.pos[0] >= 0.0 && p.pos[0] <= len && p.pos[1] >= 0.0 && p.pos[1] <= 7.0));
    }

    #[test]
    fn an_unknown_character_is_a_gap_not_a_crash_and_makers_get_their_colour() {
        let (v, _) = build_tape(&[("A~B".to_string(), [1.0, 0.0, 0.0])], 1.0);
        assert!(!v.is_empty());
        let segs = segments_for(&["Farsight Optics".to_string(), "hello".to_string()]);
        assert_ne!(segs[0].1, segs[1].1);
    }

    #[test]
    fn the_story_text_lays_out_in_a_sane_number_of_quads() {
        let d = std::fs::read_to_string(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/story/beats.json")).unwrap();
        let data = pixbots_build::story::parse(&d).unwrap();
        let lines = data.ticker_lines(150).unwrap();
        let (v, len) = build_tape(&segments_for(&lines), 1.0);
        assert!(v.len() / 6 < 6000, "{} quads", v.len() / 6);
        assert!(len > 400.0 && len < 3000.0, "tape length {len}");
    }
}
