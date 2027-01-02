//! Shapes, letters and icons in pixel space, and the canvas they are laid on.

/// An icon for a tile type as polylines in a -1..1 square (y down): the flat garage draws them in yellow on a dark hex. None: the type has no icon yet.
pub fn tile_icon(tile_type: &str) -> Option<&'static [&'static [(f32, f32)]]> {
    Some(match tile_type {
        "Core Reactor" => &[
            &[(-0.7, 0.0), (-0.35, -0.6), (0.35, -0.6), (0.7, 0.0), (0.35, 0.6), (-0.35, 0.6), (-0.7, 0.0)],
            &[(-0.2, 0.0), (0.2, 0.0)],
            &[(0.0, -0.2), (0.0, 0.2)],
        ],
        "Microcore" => &[&[(-0.4, 0.0), (-0.2, -0.35), (0.2, -0.35), (0.4, 0.0), (0.2, 0.35), (-0.2, 0.35), (-0.4, 0.0)]],
        "Amplifier" => &[&[(-0.6, 0.5), (0.0, -0.6), (0.6, 0.5)], &[(-0.6, 0.0), (0.0, -1.0), (0.6, 0.0)]],
        "Reflector" => &[&[(-0.7, 0.6), (0.0, -0.6), (0.7, 0.6)]],
        "Directional Conduit" => &[&[(-0.8, 0.0), (0.8, 0.0)], &[(0.3, -0.4), (0.8, 0.0), (0.3, 0.4)]],
        "Weapon Mount" => &[
            &[(-0.7, 0.0), (-0.2, 0.0)],
            &[(0.2, 0.0), (0.7, 0.0)],
            &[(0.0, -0.7), (0.0, -0.2)],
            &[(0.0, 0.2), (0.0, 0.7)],
            &[(-0.3, -0.3), (0.3, -0.3), (0.3, 0.3), (-0.3, 0.3), (-0.3, -0.3)],
        ],
        "Splitter" => &[&[(-0.8, 0.0), (-0.1, 0.0)], &[(-0.1, 0.0), (0.7, -0.6)], &[(-0.1, 0.0), (0.7, 0.6)], &[(-0.1, 0.0), (0.8, 0.0)]],
        "Structural Strut" => &[&[(-0.6, -0.6), (0.6, 0.6)], &[(0.6, -0.6), (-0.6, 0.6)]],
        "Energy Intake" => &[&[(-0.8, 0.0), (0.2, 0.0)], &[(-0.2, -0.4), (0.3, 0.0), (-0.2, 0.4)], &[(0.5, -0.6), (0.5, 0.6)]],
        "Torso Return" | "Accessory Return" => &[&[(-0.5, -0.6), (-0.5, 0.6)], &[(-0.3, 0.0), (0.8, 0.0)], &[(0.4, -0.4), (0.8, 0.0), (0.4, 0.4)]],
        "Elemental Infuser" | "Catalyst" | "Filter" => &[&[(0.0, -0.8), (0.55, 0.0), (0.0, 0.8), (-0.55, 0.0), (0.0, -0.8)]],
        "Drone Bay" => &[&[(-0.7, 0.3), (-0.2, -0.5), (0.2, -0.5), (0.7, 0.3), (-0.7, 0.3)], &[(-0.4, 0.6), (0.4, 0.6)]],
        "Missile Rack" => {
            &[&[(-0.5, 0.7), (-0.5, -0.2), (-0.3, -0.7), (-0.1, -0.2), (-0.1, 0.7)], &[(0.1, 0.7), (0.1, -0.2), (0.3, -0.7), (0.5, -0.2), (0.5, 0.7)]]
        }
        "Shield Generator" | "Reactive Plating" => &[&[(-0.6, -0.5), (0.0, -0.8), (0.6, -0.5), (0.5, 0.3), (0.0, 0.8), (-0.5, 0.3), (-0.6, -0.5)]],
        "Heal Beacon" | "Heartwood Beacon" => &[&[(0.0, -0.7), (0.0, 0.7)], &[(-0.7, 0.0), (0.7, 0.0)]],
        "Accumulator" | "Buffer Cell" => &[&[(-0.5, -0.7), (0.5, -0.7), (0.5, 0.7), (-0.5, 0.7), (-0.5, -0.7)], &[(-0.5, 0.0), (0.5, 0.0)]],
        _ => return None,
    })
}

/// Collects triangles in pixel space for one colour.
pub struct Batch {
    w: f32,
    h: f32,
    pub(super) verts: Vec<f32>,
}

/// Greedy word wrap of one line to `max_w` pixels at glyph height `h`; a continuation keeps the "!" marker of its line.
pub(super) fn wrap_line(line: &str, h: f32, max_w: f32) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    let mut cur = String::new();
    // words, and each character of a script that has no spaces on its own
    let mut words: Vec<(bool, String)> = Vec::new();
    for word in line.split_whitespace() {
        let mut spaced = true;
        let mut run = String::new();
        for c in word.chars() {
            if pixbots_build::lang::breaks_anywhere(c) {
                if !run.is_empty() {
                    words.push((std::mem::take(&mut spaced), std::mem::take(&mut run)));
                }
                words.push((std::mem::take(&mut spaced), c.to_string()));
            } else {
                run.push(c);
            }
        }
        if !run.is_empty() {
            words.push((spaced, run));
        }
    }
    for (spaced, word) in words {
        let cand = if cur.is_empty() { word.clone() } else { format!("{cur}{}{word}", if spaced { " " } else { "" }) };
        if Batch::text_width(&cand, h) > max_w && !cur.is_empty() {
            out.push(std::mem::take(&mut cur));
            cur = if line.starts_with('!') { format!("! {word}") } else { word };
        } else {
            cur = cand;
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

impl Batch {
    pub fn new(w: f32, h: f32) -> Batch {
        Batch { w, h, verts: Vec::with_capacity(512) }
    }

    fn push(&mut self, x: f32, y: f32) {
        self.verts.push(x / self.w * 2.0 - 1.0);
        self.verts.push(1.0 - y / self.h * 2.0);
    }

    pub fn rect(&mut self, x: f32, y: f32, w: f32, h: f32) {
        for (px, py) in [(x, y), (x + w, y), (x + w, y + h), (x, y), (x + w, y + h), (x, y + h)] {
            self.push(px, py);
        }
    }

    pub fn line(&mut self, x0: f32, y0: f32, x1: f32, y1: f32, thick: f32) {
        let (dx, dy) = (x1 - x0, y1 - y0);
        let len = (dx * dx + dy * dy).sqrt().max(1e-3);
        let (nx, ny) = (-dy / len * thick * 0.5, dx / len * thick * 0.5);
        let q = [(x0 + nx, y0 + ny), (x1 + nx, y1 + ny), (x1 - nx, y1 - ny), (x0 - nx, y0 - ny)];
        for i in [0usize, 1, 2, 0, 2, 3] {
            self.push(q[i].0, q[i].1);
        }
    }

    /// A filled pointy-top hexagon of circumradius `r`.
    pub fn hex(&mut self, cx: f32, cy: f32, r: f32) {
        let pt = |i: u32| {
            let a = (60.0 * i as f32 - 30.0).to_radians();
            (cx + r * a.cos(), cy + r * a.sin())
        };
        for i in 0..6 {
            let (a, b) = (pt(i), pt(i + 1));
            for (x, y) in [(cx, cy), a, b] {
                self.push(x, y);
            }
        }
    }

    pub fn hex_outline(&mut self, cx: f32, cy: f32, r: f32, thick: f32) {
        for i in 0..6u32 {
            let a0 = (60.0 * i as f32 - 30.0).to_radians();
            let a1 = (60.0 * (i + 1) as f32 - 30.0).to_radians();
            self.line(cx + r * a0.cos(), cy + r * a0.sin(), cx + r * a1.cos(), cy + r * a1.sin(), thick);
        }
    }

    pub fn ring(&mut self, cx: f32, cy: f32, r: f32, thick: f32, segs: u32) {
        for i in 0..segs {
            let a0 = i as f32 / segs as f32 * std::f32::consts::TAU;
            let a1 = (i + 1) as f32 / segs as f32 * std::f32::consts::TAU;
            self.line(cx + r * a0.cos(), cy + r * a0.sin(), cx + r * a1.cos(), cy + r * a1.sin(), thick);
        }
    }

    /// Stroke font on a 3 x 5 grid (x 0..2, y 0..4): each glyph is a list of polylines. Enough for prompts and labels.
    fn glyph(c: char) -> &'static [&'static [(u8, u8)]] {
        match c.to_ascii_uppercase() {
            'A' => &[&[(0, 4), (0, 1), (1, 0), (2, 1), (2, 4)], &[(0, 2), (2, 2)]],
            'B' => &[&[(0, 0), (1, 0), (2, 1), (1, 2), (0, 2)], &[(0, 2), (1, 2), (2, 3), (1, 4), (0, 4)], &[(0, 0), (0, 4)]],
            'C' => &[&[(2, 0), (0, 0), (0, 4), (2, 4)]],
            'D' => &[&[(0, 0), (0, 4), (1, 4), (2, 3), (2, 1), (1, 0), (0, 0)]],
            'E' => &[&[(2, 0), (0, 0), (0, 4), (2, 4)], &[(0, 2), (1, 2)]],
            'F' => &[&[(2, 0), (0, 0), (0, 4)], &[(0, 2), (1, 2)]],
            'G' => &[&[(2, 0), (0, 0), (0, 4), (2, 4), (2, 2), (1, 2)]],
            'H' => &[&[(0, 0), (0, 4)], &[(2, 0), (2, 4)], &[(0, 2), (2, 2)]],
            'I' => &[&[(0, 0), (2, 0)], &[(1, 0), (1, 4)], &[(0, 4), (2, 4)]],
            'J' => &[&[(2, 0), (2, 4), (0, 4), (0, 3)]],
            'K' => &[&[(0, 0), (0, 4)], &[(2, 0), (0, 2), (2, 4)]],
            'L' => &[&[(0, 0), (0, 4), (2, 4)]],
            'M' => &[&[(0, 4), (0, 0), (1, 2), (2, 0), (2, 4)]],
            'N' => &[&[(0, 4), (0, 0), (2, 4), (2, 0)]],
            // chamfered corners: the digit 0 is a plain box, and a key sheet must tell the letter from the digit
            'O' => &[&[(0, 1), (1, 0), (2, 1), (2, 3), (1, 4), (0, 3), (0, 1)]],
            'P' => &[&[(0, 4), (0, 0), (2, 0), (2, 2), (0, 2)]],
            'Q' => &[&[(0, 0), (2, 0), (2, 4), (0, 4), (0, 0)], &[(1, 3), (2, 4)]],
            'R' => &[&[(0, 4), (0, 0), (2, 0), (2, 2), (0, 2)], &[(1, 2), (2, 4)]],
            'S' => &[&[(2, 0), (0, 0), (0, 2), (2, 2), (2, 4), (0, 4)]],
            'T' => &[&[(0, 0), (2, 0)], &[(1, 0), (1, 4)]],
            'U' => &[&[(0, 0), (0, 4), (2, 4), (2, 0)]],
            'V' => &[&[(0, 0), (1, 4), (2, 0)]],
            'W' => &[&[(0, 0), (0, 4), (1, 2), (2, 4), (2, 0)]],
            'X' => &[&[(0, 0), (2, 4)], &[(2, 0), (0, 4)]],
            'Y' => &[&[(0, 0), (1, 2), (2, 0)], &[(1, 2), (1, 4)]],
            'Z' => &[&[(0, 0), (2, 0), (0, 4), (2, 4)]],
            '-' => &[&[(0, 2), (2, 2)]],
            '/' => &[&[(0, 4), (2, 0)]],
            ':' => &[&[(1, 1), (1, 1)], &[(1, 3), (1, 3)]],
            '.' => &[&[(1, 4), (1, 4)]],
            '+' => &[&[(0, 2), (2, 2)], &[(1, 1), (1, 3)]],
            ',' => &[&[(1, 3), (0, 4)]],
            '!' => &[&[(1, 0), (1, 2)], &[(1, 4), (1, 4)]],
            '?' => &[&[(0, 1), (0, 0), (2, 0), (2, 2), (1, 2), (1, 3)], &[(1, 4), (1, 4)]],
            '\'' | '`' => &[&[(1, 0), (1, 1)]],
            '"' => &[&[(0, 0), (0, 1)], &[(2, 0), (2, 1)]],
            '(' => &[&[(2, 0), (1, 1), (1, 3), (2, 4)]],
            ')' => &[&[(0, 0), (1, 1), (1, 3), (0, 4)]],
            ';' => &[&[(1, 1), (1, 1)], &[(1, 3), (0, 4)]],
            '_' => &[&[(0, 4), (2, 4)]],
            '*' => &[&[(0, 1), (2, 3)], &[(2, 1), (0, 3)], &[(1, 0), (1, 4)]],
            '=' => &[&[(0, 1), (2, 1)], &[(0, 3), (2, 3)]],
            '<' => &[&[(2, 0), (0, 2), (2, 4)]],
            '>' => &[&[(0, 0), (2, 2), (0, 4)]],
            'ß' => &[&[(0, 4), (0, 0), (2, 0), (2, 1), (1, 2), (2, 3), (2, 4), (1, 4)]],
            '¿' => &[&[(2, 3), (2, 4), (0, 4), (0, 2), (1, 2), (1, 1)], &[(1, 0), (1, 0)]],
            '¡' => &[&[(1, 4), (1, 2)], &[(1, 0), (1, 0)]],
            _ => &[],
        }
    }

    /// One seven-segment digit, `h` tall, top-left at (x, y).
    pub fn digit(&mut self, x: f32, y: f32, h: f32, d: u8, thick: f32) {
        // segments: a top, b upper right, c lower right, d bottom, e lower left, f upper left, g middle
        const SEG: [[bool; 7]; 10] = [
            [true, true, true, true, true, true, false],
            [false, true, true, false, false, false, false],
            [true, true, false, true, true, false, true],
            [true, true, true, true, false, false, true],
            [false, true, true, false, false, true, true],
            [true, false, true, true, false, true, true],
            [true, false, true, true, true, true, true],
            [true, true, true, false, false, false, false],
            [true, true, true, true, true, true, true],
            [true, true, true, true, false, true, true],
        ];
        let w = h * 0.5;
        let (x1, ym, y1) = (x + w, y + h * 0.5, y + h);
        let s = SEG[(d % 10) as usize];
        let lines = [(x, y, x1, y), (x1, y, x1, ym), (x1, ym, x1, y1), (x, y1, x1, y1), (x, ym, x, y1), (x, y, x, ym), (x, ym, x1, ym)];
        for (on, l) in s.iter().zip(lines) {
            if *on {
                self.line(l.0, l.1, l.2, l.3, thick);
            }
        }
    }

    /// The room one character takes: a cell, two for the wide Chinese, Japanese and Korean ones, none for a mark that sits on another.
    fn advance(c: char, h: f32) -> f32 {
        let adv = h * 0.78;
        if pixbots_build::lang::zero_width(c) {
            0.0
        } else if Self::stroked(c).is_none() && crate::font::glyph(c).is_some_and(|g| g.width == 16) {
            adv * 2.0
        } else {
            adv
        }
    }

    /// How the stroke font draws `c`: the letter to draw and its mark. None: it has no such letter.
    fn stroked(c: char) -> Option<(char, Option<pixbots_build::lang::Accent>)> {
        let (c, accent) = match pixbots_build::lang::decompose(c) {
            Some((plain, a)) => (plain, Some(a)),
            None => (c, None),
        };
        (c == ' ' || c.is_ascii_digit() || !Self::glyph(c).is_empty()).then_some((c, accent))
    }

    /// The text as it is drawn: translated, and in left-to-right order.
    fn shown(text: &str) -> String {
        pixbots_build::lang::visual(&pixbots_build::lang::tr(text)).into_owned()
    }

    /// Width in pixels of `text` at height `h` (see `text`).
    pub fn text_width(text: &str, h: f32) -> f32 {
        (Self::shown(text).chars().map(|c| Self::advance(c, h)).sum::<f32>() - h * 0.28).max(0.0)
    }

    /// A letter from the bitmap font, on the stroke font's baseline: each row's runs of pixels as bars.
    fn pixels(&mut self, x: f32, y: f32, h: f32, g: &crate::font::Glyph) {
        let px = h * 0.78 / 9.0;
        let top = y + h - 14.0 * px; // Unifont's baseline is under its 14th row
        for (row, bits) in g.rows.iter().enumerate() {
            let mut col = 0;
            while col < 16 {
                if bits & (0x8000 >> col) == 0 {
                    col += 1;
                    continue;
                }
                let start = col;
                while col < 16 && bits & (0x8000 >> col) != 0 {
                    col += 1;
                }
                self.rect(x + start as f32 * px, top + row as f32 * px, (col - start) as f32 * px, px);
            }
        }
    }

    /// Text in the stroke font (digits use the seven-segment digits), other scripts in the bitmap font; `h` is the glyph height,
    /// top-left at (x, y).
    pub fn text(&mut self, x: f32, y: f32, h0: f32, text: &str, thick: f32) {
        let mut cx = x;
        for ch in Self::shown(text).chars() {
            let adv = Self::advance(ch, h0);
            let Some((ch, accent)) = Self::stroked(ch) else {
                if let Some(g) = crate::font::glyph(ch) {
                    // a mark sits over the cell just drawn
                    self.pixels(if adv == 0.0 { (cx - h0 * 0.78).max(x) } else { cx }, y, h0, g);
                }
                cx += adv;
                continue;
            };
            // lower case is drawn as small capitals standing on the same baseline
            let (h, y) = if ch.is_ascii_lowercase() { (h0 * 0.74, y + h0 * 0.26) } else { (h0, y) };
            let gw = h * 0.5;
            if let Some(a) = accent {
                self.accent(cx, y, gw, h, a, thick);
            }
            if let Some(d) = ch.to_digit(10) {
                self.digit(cx, y, h, d as u8, thick);
            } else {
                for stroke in Self::glyph(ch) {
                    for w in stroke.windows(2) {
                        let p = |(gx, gy): (u8, u8)| (cx + gx as f32 / 2.0 * gw, y + gy as f32 / 4.0 * h);
                        let (a, b) = (p(w[0]), p(w[1]));
                        self.line(a.0, a.1, b.0, b.1, thick);
                    }
                    if stroke.len() == 1 || (stroke.len() == 2 && stroke[0] == stroke[1]) {
                        let (px, py) = (cx + stroke[0].0 as f32 / 2.0 * gw, y + stroke[0].1 as f32 / 4.0 * h);
                        self.rect(px - thick * 0.6, py - thick * 0.6, thick * 1.2, thick * 1.2);
                    }
                }
            }
            cx += adv;
        }
    }

    /// The mark of an accented letter, over (or for a cedilla under) a glyph `gw` wide and `h` tall at (x, y).
    fn accent(&mut self, x: f32, y: f32, gw: f32, h: f32, a: pixbots_build::lang::Accent, thick: f32) {
        use pixbots_build::lang::Accent as A;
        let (top, low, m) = (y - h * 0.3, y - h * 0.12, x + gw * 0.5);
        match a {
            A::Acute => self.line(m - gw * 0.1, low, m + gw * 0.3, top, thick),
            A::Grave => self.line(m - gw * 0.3, top, m + gw * 0.1, low, thick),
            A::Circumflex => {
                self.line(m - gw * 0.35, low, m, top, thick);
                self.line(m, top, m + gw * 0.35, low, thick);
            }
            A::Umlaut => {
                for dx in [-0.3f32, 0.3] {
                    self.rect(m + gw * dx - thick * 0.6, y - h * 0.2 - thick * 0.6, thick * 1.2, thick * 1.2);
                }
            }
            A::Tilde => {
                self.line(m - gw * 0.4, low, m - gw * 0.15, top, thick);
                self.line(m - gw * 0.15, top, m + gw * 0.15, low, thick);
                self.line(m + gw * 0.15, low, m + gw * 0.4, top, thick);
            }
            A::Ring => {
                self.ring(m, y - h * 0.22, h * 0.09, thick, 8);
            }
            A::Cedilla => self.line(m, y + h, m - gw * 0.2, y + h * 1.22, thick),
        }
    }

    /// A signed integer in seven-segment digits; returns the width used.
    pub fn number(&mut self, x: f32, y: f32, h: f32, value: i32, thick: f32) -> f32 {
        let mut cx = x;
        let step = h * 0.5 + h * 0.35;
        if value < 0 {
            self.line(cx, y + h * 0.5, cx + h * 0.4, y + h * 0.5, thick);
            cx += h * 0.4 + h * 0.3;
        }
        let digits: Vec<u8> = value.unsigned_abs().to_string().bytes().map(|b| b - b'0').collect();
        for d in digits {
            self.digit(cx, y, h, d, thick);
            cx += step;
        }
        cx - x
    }

    pub fn is_empty(&self) -> bool {
        self.verts.is_empty()
    }
}

/// A picture made of flat-coloured shapes, bottom to top: what every panel draws into. It holds no graphics state, so a panel can be tested by looking
/// at what it put here; `Hud::submit` is the only thing that sends one to the graphics card.
pub struct Canvas {
    pub w: f32,
    pub h: f32,
    pub(super) layers: Vec<(Batch, [f32; 4])>,
}

impl Canvas {
    pub fn new(w: f32, h: f32) -> Canvas {
        Canvas { w, h, layers: Vec::new() }
    }

    /// An empty batch of shapes for this canvas.
    pub fn batch(&self) -> Batch {
        Batch::new(self.w, self.h)
    }

    /// Lay a batch over what is there, in one colour (an empty one is dropped).
    pub fn fill(&mut self, batch: Batch, color: [f32; 4]) {
        if !batch.is_empty() {
            self.layers.push((batch, color));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_sim::LootTile;

    #[test]
    fn the_longest_stake_fits_its_card() {
        let worst = ["Shield Generator", "Elemental Infuser", "Cloak Generator"].map(|k| LootTile::new(k, 3));
        let [_, _, cw, ch] = crate::draft::card_rects(1280.0, 720.0, 2)[0];
        let lines = wrap_line(&crate::stakes::card_text(&worst), 10.5, cw - 28.0).len();
        assert!(lines <= ((ch - 66.0) / 16.0) as usize, "{lines} lines");
    }

    #[test]
    fn the_words_on_the_cards_before_a_tournament_fit() {
        let name = "WWWWWWWWWWWWWWWW";
        for (now, n, other) in [(crate::WeighIn::Offer, 2, None), (crate::WeighIn::Ask, 3, None), (crate::WeighIn::Ask, 4, Some(name))] {
            let keys = ["1", "2", "3", "4"].map(String::from);
            let (head, cards) = crate::app::weigh::cards(now, (1234, 1000), 9975, "Mythic Grand Championship", other, keys);
            assert_eq!(cards.len(), n);
            let [_, _, cw, ch] = crate::draft::card_rects(1280.0, 720.0, n)[0];
            for c in &cards {
                let lines = wrap_line(&c.text, 10.5, cw - 28.0).len();
                assert!(lines <= ((ch - 66.0) / 16.0) as usize, "{}: {lines} lines", c.kind);
            }
            assert!(Batch::text_width(&head, 16.0) < 1240.0, "{head}");
        }
    }
}
