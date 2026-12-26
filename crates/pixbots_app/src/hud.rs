//! Screen-space HUD drawn after the scene: the aim reticle (zooms in as the torso catches the aim), the torso marker, a line between
//! them, and an optional cockpit frame. Pixel coordinates, origin top-left. One tiny shader, one streamed vertex buffer.

use glow::HasContext;

const VS: &str = r#"#version 330 core
layout(location=0) in vec2 aPos;
void main(){ gl_Position = vec4(aPos, 0.0, 1.0); }"#;

const FS: &str = r#"#version 330 core
uniform vec4 uColor;
out vec4 oColor;
void main(){ oColor = uColor; }"#;

/// HUD colour theme: amber (default) or green phosphor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HudTheme {
    Amber,
    Green,
}

impl HudTheme {
    pub fn next(self) -> HudTheme {
        match self {
            HudTheme::Amber => HudTheme::Green,
            HudTheme::Green => HudTheme::Amber,
        }
    }
    pub fn label(self) -> &'static str {
        match self {
            HudTheme::Amber => "amber",
            HudTheme::Green => "green",
        }
    }
    pub fn parse(s: &str) -> Option<HudTheme> {
        match s.to_ascii_lowercase().as_str() {
            "amber" | "orange" => Some(HudTheme::Amber),
            "green" => Some(HudTheme::Green),
            _ => None,
        }
    }
    /// Main reticle / frame colour.
    pub fn accent(self) -> [f32; 3] {
        match self {
            HudTheme::Amber => [1.0, 0.82, 0.30],
            HudTheme::Green => [0.35, 1.0, 0.45],
        }
    }
    /// Torso marker colour (contrasts with the accent).
    pub fn secondary(self) -> [f32; 3] {
        match self {
            HudTheme::Amber => [0.55, 0.95, 1.0],
            HudTheme::Green => [0.85, 1.0, 0.85],
        }
    }
}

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

pub struct Hud {
    prog: glow::Program,
    vao: glow::VertexArray,
    vbo: glow::Buffer,
    u_color: Option<glow::UniformLocation>,
}

/// Collects triangles in pixel space for one colour.
pub struct Batch {
    w: f32,
    h: f32,
    verts: Vec<f32>,
}

/// Greedy word wrap of one line to `max_w` pixels at glyph height `h`; a continuation keeps the "!" marker of its line.
fn wrap_line(line: &str, h: f32, max_w: f32) -> Vec<String> {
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

/// The run status shown while fighting: your core integrity, the wave, enemies left and the score.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct GameHud {
    pub wave: u32,
    pub enemies: u32,
    pub score: u32,
    pub integrity: f32,
    /// What is left of each region (torso, head, left arm, right arm, left leg, right leg): the paper doll.
    pub regions: [f32; 6],
    /// Lives left including the one in play (0 = lives are off) and seconds until the core reboots (0 = running).
    pub lives: u32,
    pub reboot: f32,
    /// The shield pool as a fraction left (0..1), when the bot has one.
    pub shield: Option<f32>,
    /// This wave's house rule (name, blurb), None for a plain wave.
    pub rule: Option<(&'static str, &'static str)>,
}

/// The extraction objective: the countdown, then a compass arrow (or an on-screen marker) and the distance.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct ExtractHud {
    /// Seconds until the marker appears (0 once it is up).
    pub left: f32,
    /// The marker is the optional exit to the garage (continuous waves), not a wave objective.
    pub optional: bool,
    /// Once up: where to draw the arrow (px), the direction it points (radians, 0 = right), the distance (m), and whether the marker is on screen.
    pub arrow: Option<([f32; 2], f32, f32, bool)>,
}

/// The shop board during a tournament: the three brackets as columns of names still in (the mark: 0 plain, 1 the player's next opponent, 2 the player), those who
/// are out, the last round's results and a line of what Enter does.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct TournamentBoard {
    pub title: String,
    pub columns: Vec<(String, Vec<(String, u8)>)>,
    pub out: Vec<String>,
    pub last: Vec<String>,
    pub footer: String,
}

/// The minimap: the table seen from above, north up.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Minimap {
    /// Half the table size (x, z) in metres.
    pub half: [f32; 2],
    /// The player: x, z, torso yaw.
    pub player: [f32; 3],
    /// Live enemies (x, z).
    pub enemies: Vec<[f32; 2]>,
    /// Your own vehicles and bots (x, z).
    pub friends: Vec<[f32; 2]>,
    /// Capture rings: centre x, z, radius, colour, progress.
    pub zones: Vec<([f32; 2], f32, [f32; 3], f32)>,
    /// The extraction marker, once it is up.
    pub marker: Option<[f32; 2]>,
    /// Ground vents: position, lava (else geyser), and whether it is warning or erupting.
    pub vents: Vec<([f32; 2], bool, bool)>,
}

/// Where the minimap is drawn: x, y, width, height (design pixels).
pub fn minimap_rect(w: f32) -> [f32; 4] {
    [w - 24.0 - 150.0, 48.0, 150.0, 150.0]
}

/// Colour of a paper-doll box for what is left of its region.
pub fn doll_rgb(left: f32) -> [f32; 3] {
    if left <= 0.0 {
        [0.30, 0.30, 0.34]
    } else if left < 0.34 {
        [1.0, 0.30, 0.25]
    } else if left < 0.67 {
        [1.0, 0.72, 0.20]
    } else {
        [0.35, 0.85, 0.50]
    }
}

/// The paper doll's boxes as (region index, x, y, w, h) in a 60 x 96 cell, the same cell for any size.
pub const DOLL_BOXES: [(usize, f32, f32, f32, f32); 6] = [
    (1, 22.0, 0.0, 16.0, 14.0),
    (0, 18.0, 17.0, 24.0, 32.0),
    (2, 4.0, 17.0, 11.0, 32.0),
    (3, 45.0, 17.0, 11.0, 32.0),
    (4, 16.0, 52.0, 12.0, 40.0),
    (5, 32.0, 52.0, 12.0, 40.0),
];

/// What the HUD needs each frame (screen-space points are `None` when behind the camera).
/// Loot read-out: haul totals, pickup toasts (text, rarity, age in seconds) and the debug grant panel.
#[derive(Clone, Debug, Default)]
pub struct LootHud {
    pub haul: Option<(u32, u32)>,
    pub toasts: Vec<(String, u8, f32)>,
    /// Debug panel lines: (text, selected). Empty when closed.
    pub debug: Vec<(String, bool)>,
    /// The draft's three cards (text, rarity) while they are up; empty otherwise.
    pub draft: Vec<(String, u8)>,
    /// The Training lesson in play (training.rs).
    pub lesson: Option<LessonHud>,
    /// Live-bound drive controls card shown in wave 1 until used or toggled.
    pub controls_card: Vec<String>,
}

/// The lesson panel: the teacher's lines, the goal with a bar, and what to press when it is done.
#[derive(Clone, Debug, Default)]
pub struct LessonHud {
    pub teacher: String,
    pub title: String,
    pub lines: Vec<String>,
    pub goal: String,
    pub progress: f32,
    pub done: Option<String>,
}

/// Rarity colours (shared by the HUD and the pickups on the table): grey, green, blue, gold, magenta.
/// The colour-vision profile in use (Settings): 0 off, 1 deuteranopia, 2 protanopia, 3 tritanopia.
pub static VISION: std::sync::atomic::AtomicU8 = std::sync::atomic::AtomicU8::new(0);
pub const VISION_NAMES: [&str; 4] = ["OFF", "DEUTERANOPIA", "PROTANOPIA", "TRITANOPIA"];

pub fn vision() -> u8 {
    VISION.load(std::sync::atomic::Ordering::Relaxed)
}

/// Grey and four rarities that stay apart for each profile.
const RARITY: [[[f32; 3]; 5]; 3] = [
    // deuteranopia: nothing differs by red against green alone (Okabe-Ito)
    [[0.78, 0.80, 0.84], [0.34, 0.71, 0.91], [0.00, 0.45, 0.70], [0.90, 0.62, 0.00], [0.80, 0.47, 0.65]],
    // protanopia: reds look dark, so the warm end is carried by yellow and a light pink
    [[0.72, 0.74, 0.78], [0.40, 0.80, 1.00], [0.10, 0.35, 0.85], [0.98, 0.85, 0.15], [1.00, 0.65, 0.80]],
    // tritanopia: nothing differs by blue against yellow alone
    [[0.78, 0.80, 0.84], [0.00, 0.72, 0.62], [0.00, 0.42, 0.45], [0.95, 0.35, 0.30], [1.00, 0.70, 0.75]],
];

pub fn rarity_rgb(r: u8) -> [f32; 3] {
    if vision() > 0 {
        return RARITY[(vision() as usize - 1).min(2)][r.min(4) as usize];
    }
    match r {
        0 => [0.78, 0.80, 0.84],
        1 => [0.35, 0.85, 0.40],
        2 => [0.30, 0.55, 1.00],
        3 => [1.00, 0.70, 0.15],
        _ => [0.95, 0.30, 0.95],
    }
}

/// The player's own UI scale on top of the automatic one (Settings / `--ui-scale`), as f32 bits; 1.0 by default.
pub static UI_SCALE_USER: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0x3f80_0000);

/// How big the HUD is drawn on a screen `h` pixels tall: it is laid out for a 720-pixel-tall screen and scaled up from there (2026-11-27: at
/// 1080p and above it was drawn in fixed pixels and came out tiny), times the player's own setting.
pub fn ui_scale(h: f32) -> f32 {
    let user = f32::from_bits(UI_SCALE_USER.load(std::sync::atomic::Ordering::Relaxed));
    ((h / 720.0).max(1.0) * user).clamp(0.75, 4.0)
}

/// The size the HUD lays itself out in for a real screen of w x h (the screen divided by `ui_scale`).
pub fn logical_size(w: f32, h: f32) -> (f32, f32, f32) {
    let s = ui_scale(h);
    (w / s, h / s, s)
}

/// One slot card in the 5-slot Carrier Setup Garage.
#[derive(Clone, Debug)]
pub struct CarrierSetupSlot {
    pub title: String,
    pub unit_name: String,
    pub unit_tag: String,
    pub stats_line: String,
    pub color: [f32; 3],
    pub selected: bool,
    pub hovered: bool,
    pub configurable: bool,
    pub dropdown_open: bool,
    pub options: Vec<String>,
}

/// The 5-slot Carrier Setup Garage overlay.
#[derive(Clone, Debug)]
pub struct CarrierBarView {
    /// What is going on: supply, the two carriers, how to give orders.
    pub lines: Vec<String>,
    /// The commands, each with whether it can be paid for now.
    pub buttons: Vec<(String, bool)>,
    /// The selection box being dragged (x, y, w, h in design pixels).
    pub drag: Option<[f32; 4]>,
    /// Where the last order was given, while it is still shown (design pixels).
    pub mark: Option<[f32; 2]>,
    /// The selected squad bots on screen (vehicles wear their ring on the table).
    pub picked: Vec<[f32; 2]>,
}

/// The carrier command bar's buttons, centred along the bottom (the lines sit above them).
pub fn carrier_bar_rects(w: f32, h: f32, n: usize) -> Vec<[f32; 4]> {
    let gap = 6.0;
    let bw = ((w - 40.0 - gap * (n.max(1) - 1) as f32) / n.max(1) as f32).min(170.0);
    let x0 = (w - bw * n as f32 - gap * (n.max(1) - 1) as f32) * 0.5;
    (0..n).map(|i| [x0 + i as f32 * (bw + gap), h - 52.0, bw, 36.0]).collect()
}

#[derive(Clone, Debug)]
pub struct CarrierSetupView {
    pub slots: Vec<CarrierSetupSlot>,
    pub hint: String,
}

/// Screen rectangles for one Carrier Setup slot card (shared between drawing and hit testing).
#[derive(Clone, Copy, Debug)]
pub struct CarrierSlotRects {
    pub card: [f32; 4],
    pub hex_center: [f32; 2],
    pub hex_r: f32,
    pub prev_btn: [f32; 4],
    pub dropdown: [f32; 4],
    pub next_btn: [f32; 4],
    pub config: [f32; 4],
}

pub fn carrier_setup_rects(w: f32, h: f32, n: usize) -> (Vec<CarrierSlotRects>, [f32; 4]) {
    let n = n.max(1);
    let margin = 28.0;
    let gap = 14.0;
    let total_w = (w - margin * 2.0).max(400.0);
    let cw = ((total_w - gap * (n as f32 - 1.0)) / n as f32).min(240.0);
    let row_w = cw * n as f32 + gap * (n as f32 - 1.0);
    let x0 = (w - row_w) * 0.5;
    let cy_card = (h * 0.16).max(90.0);
    let card_h = (h * 0.62).clamp(280.0, 400.0);
    let hex_r = (cw * 0.34).clamp(38.0, 62.0);
    let mut out = Vec::with_capacity(n);
    for i in 0..n {
        let x = x0 + i as f32 * (cw + gap);
        let hex_center = [x + cw * 0.5, cy_card + 44.0 + hex_r];
        let drop_y = hex_center[1] + hex_r + 38.0;
        let arrow_w = 26.0;
        let inner_w = (cw - 24.0 - arrow_w * 2.0 - 8.0).max(60.0);
        let prev_btn = [x + 12.0, drop_y, arrow_w, 32.0];
        let dropdown = [x + 12.0 + arrow_w + 4.0, drop_y, inner_w, 32.0];
        let next_btn = [x + 12.0 + arrow_w + 4.0 + inner_w + 4.0, drop_y, arrow_w, 32.0];
        let config = [x + 12.0, drop_y + 42.0, cw - 24.0, 30.0];
        out.push(CarrierSlotRects { card: [x, cy_card, cw, card_h], hex_center, hex_r, prev_btn, dropdown, next_btn, config });
    }
    let lw = 260.0f32.min(w - 40.0);
    let launch = [(w - lw) * 0.5, (cy_card + card_h + 24.0).min(h - 62.0), lw, 40.0];
    (out, launch)
}

pub fn carrier_dropdown_option_rect(r: &CarrierSlotRects, oi: usize, total: usize) -> [f32; 4] {
    let item_h = 26.0;
    let base_x = r.prev_btn[0];
    let total_w = r.config[2];
    let base_y = r.dropdown[1] + r.dropdown[3] + 2.0;
    if total > 5 {
        let col = oi % 2;
        let row = oi / 2;
        let col_w = (total_w - 4.0) * 0.5;
        [base_x + col as f32 * (col_w + 4.0), base_y + row as f32 * item_h, col_w, item_h]
    } else {
        [base_x, base_y + oi as f32 * item_h, total_w, item_h]
    }
}

pub struct HudFrame {
    pub loot: LootHud,
    /// The fire groups in use (only when there are two or more): a line each, lit while that group's button is held.
    pub fire_groups: Vec<(String, bool)>,
    /// A hit marker on the reticle: strength 0 to 1 (fading) and whether it was a kill.
    pub hit_marker: (f32, bool),
    pub aim_px: Option<[f32; 2]>,
    pub torso_px: Option<[f32; 2]>,
    /// Radians the aim leads the torso; drives the reticle zoom (wide while the torso is still catching up).
    pub lead: f32,
    pub cockpit: bool,
    pub show_reticle: bool,
    /// 0 = normal view, 1 = fully zoomed (right mouse button held). Not read by the HUD yet (the zoom window uses `inset`).
    #[allow(dead_code)]
    pub zoom: f32,
    /// Zoom window rectangle (x, y from the top, width, height) in pixels, when it is up.
    pub inset: Option<[f32; 4]>,
    pub theme: HudTheme,
    /// Engine-power gauge: (lever setting, actual signed speed as a fraction of top speed), both -0.4..1. None when not in cruise mode.
    pub gauge: Option<(f32, f32)>,
    pub game: Option<GameHud>,
    /// Selected weapon (index into the roster); the roster is listed bottom right with this one lit.
    pub weapon: Option<usize>,
    /// A subtitle for a sound, bottom centre.
    pub subtitle: Option<String>,
    /// Garage inspector: (title, detail) for the plate under the crosshair, and whether to draw the crosshair.
    pub inspector: Option<(String, String)>,
    /// The garage editor's panel (the haul, the energy summary, the keys).
    pub garage_panel: Option<crate::garage::Panel>,
    /// The flat garage screen: tabs, the part's hex grid, the action bar.
    pub flat: Option<crate::flat::Flat>,
    /// Timed buffs and statuses running: (label, colour, seconds left, seconds in full).
    pub chips: Vec<(String, [f32; 3], f32, f32)>,
    /// The power-ups held (name, colour, selected) and the line under them (keys and the wave they last until), when power-ups are on.
    pub powers: Option<(Vec<(String, [f32; 3], bool)>, String)>,
    /// Damage numbers on screen: where, the text, its height and colour (feel.rs).
    pub numbers: Vec<([f32; 2], String, f32, [f32; 4])>,
    /// Hits on the player: an arc at the screen's edge toward each (where, alpha); the red edge (0..1); the low-health pulse (0..1).
    pub hurt: Vec<([f32; 2], f32)>,
    pub hurt_edge: f32,
    pub low_pulse: f32,
    /// The end-of-wave tally: title and lines (label, value, colour, alpha).
    pub tally: Option<(String, Vec<(String, String, [f32; 3], f32)>)>,
    /// The crate reveal under the tally: (label, rarity, turned over 0..1, arrival flash 1..0, fade).
    pub reveal: Vec<(String, u8, f32, f32, f32)>,
    /// The boss: name, body left (0..1), the trailing chip, and the intro card's alpha.
    pub boss: Option<(String, f32, f32, f32)>,
    /// The bot is down: what hurt it most (label, share), for the death screen.
    pub down: Option<Vec<(String, f32)>>,
    /// The minimap, while fighting.
    pub minimap: Option<Minimap>,
    pub extract: Option<ExtractHud>,
    /// The player is standing in a capture ring: (label, colour, progress 0..1).
    pub capture: Option<(String, [f32; 3], f32)>,
    /// The War Room, drawn over everything else in the garage.
    pub warroom: Option<crate::warroom::WarRoomHud>,
    /// The tournament board over the shop table (drawn above everything but the cutscene).
    pub board: Option<TournamentBoard>,
    /// The pause menu, drawn over everything.
    pub menu: Option<crate::menu::MenuView>,
    /// A seeded run's name ("DAILY 2026-11-23", "SEED 42"), top left.
    pub run_label: Option<String>,
    pub garage_cross: Option<[f32; 2]>,
    /// A sticky note from Frank: (text, opacity 0..1).
    pub note: Option<(String, f32)>,
    /// Jumpjet fuel (0..1) when the bot has jumpjets.
    pub fuel: Option<f32>,
    /// Big message and a smaller prompt line (garage, wave cleared, game over...).
    pub banner: Option<(String, String)>,
    /// 5-slot Carrier Setup Garage overlay.
    pub carrier_setup: Option<CarrierSetupView>,
    pub carrier_bar: Option<CarrierBarView>,
}

impl Hud {
    pub fn new(gl: &glow::Context) -> Result<Hud, String> {
        unsafe {
            let compile = |kind, src: &str| -> Result<glow::Shader, String> {
                let s = gl.create_shader(kind)?;
                gl.shader_source(s, src);
                gl.compile_shader(s);
                if !gl.get_shader_compile_status(s) {
                    return Err(gl.get_shader_info_log(s));
                }
                Ok(s)
            };
            let vs = compile(glow::VERTEX_SHADER, VS)?;
            let fs = compile(glow::FRAGMENT_SHADER, FS)?;
            let prog = gl.create_program()?;
            gl.attach_shader(prog, vs);
            gl.attach_shader(prog, fs);
            gl.link_program(prog);
            if !gl.get_program_link_status(prog) {
                return Err(gl.get_program_info_log(prog));
            }
            gl.delete_shader(vs);
            gl.delete_shader(fs);
            let vao = gl.create_vertex_array()?;
            let vbo = gl.create_buffer()?;
            gl.bind_vertex_array(Some(vao));
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(vbo));
            gl.enable_vertex_attrib_array(0);
            gl.vertex_attrib_pointer_f32(0, 2, glow::FLOAT, false, 8, 0);
            Ok(Hud { u_color: gl.get_uniform_location(prog, "uColor"), prog, vao, vbo })
        }
    }

    fn flush(&self, gl: &glow::Context, batch: &Batch, color: [f32; 4]) {
        if batch.is_empty() {
            return;
        }
        unsafe {
            let bytes: &[u8] = std::slice::from_raw_parts(batch.verts.as_ptr() as *const u8, batch.verts.len() * 4);
            gl.bind_buffer(glow::ARRAY_BUFFER, Some(self.vbo));
            gl.buffer_data_u8_slice(glow::ARRAY_BUFFER, bytes, glow::STREAM_DRAW);
            gl.uniform_4_f32(self.u_color.as_ref(), color[0], color[1], color[2], color[3]);
            gl.draw_arrays(glow::TRIANGLES, 0, (batch.verts.len() / 2) as i32);
        }
    }

    /// The cutscene overlay: letterbox bars, the dialogue box with its typewriter text, and a skip hint.
    /// A panel of text lines at the top left (the DIY builder's readout): the first line large, the rest smaller, an empty line skipped.
    pub fn draw_lines(&self, gl: &glow::Context, w: f32, h: f32, lines: &[String]) {
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.prog));
            gl.bind_vertex_array(Some(self.vao));
        }
        let rows: Vec<&String> = lines.iter().filter(|l| !l.is_empty()).collect();
        let (px, py, pw) = (20.0f32, 20.0f32, 620.0f32);
        let ph = 18.0 + rows.len() as f32 * 20.0;
        let mut panel = Batch::new(w, h);
        panel.rect(px, py, pw, ph);
        self.flush(gl, &panel, [0.05, 0.07, 0.14, 0.85]);
        for (i, l) in rows.iter().enumerate() {
            let mut b = Batch::new(w, h);
            b.text(px + 14.0, py + 10.0 + i as f32 * 20.0, if i == 0 { 15.0 } else { 11.0 }, l, 1.0);
            self.flush(
                gl,
                &b,
                if i == 0 {
                    [0.70, 0.95, 1.0, 1.0]
                } else if i + 1 == rows.len() && lines.last().is_some_and(|x| !x.is_empty()) && !l.starts_with("ENTER") {
                    [1.0, 0.75, 0.40, 1.0]
                } else {
                    [0.88, 0.90, 0.96, 0.95]
                },
            );
        }
    }

    /// Draw the garage crosshair at `pos` (in logical HUD coordinates).
    pub fn draw_garage_cross(&self, gl: &glow::Context, w: f32, h: f32, [cx, cy]: [f32; 2]) {
        // A dark outline under a bright core so it reads on any plate colour: a ring, a cross with a gap in the middle, and a dot.
        let (arm, gap) = (16.0, 5.0);
        let mut shade = Batch::new(w, h);
        shade.ring(cx, cy, 11.0, 5.0, 28);
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            shade.line(cx + dx * gap, cy + dy * gap, cx + dx * arm, cy + dy * arm, 5.0);
        }
        shade.ring(cx, cy, 1.5, 4.0, 10);
        self.flush(gl, &shade, [0.0, 0.0, 0.0, 0.85]);
        let mut c = Batch::new(w, h);
        c.ring(cx, cy, 11.0, 2.0, 28);
        for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
            c.line(cx + dx * gap, cy + dy * gap, cx + dx * arm, cy + dy * arm, 2.0);
        }
        c.ring(cx, cy, 1.5, 2.0, 10);
        self.flush(gl, &c, [1.0, 0.96, 0.55, 1.0]);
    }

    pub fn draw_cutscene(&self, gl: &glow::Context, w: f32, h: f32, line: Option<(&str, &str, usize, bool)>, t: f32) {
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.prog));
            gl.bind_vertex_array(Some(self.vao));
        }
        let mut bars = Batch::new(w, h);
        bars.rect(0.0, 0.0, w, h * 0.115);
        bars.rect(0.0, h * 0.885, w, h * 0.115);
        self.flush(gl, &bars, [0.0, 0.0, 0.0, 1.0]);
        let mut hint = Batch::new(w, h);
        hint.text(w - 24.0 - Batch::text_width("esc  skip", 11.0), 12.0, 11.0, "esc  skip", 1.0);
        self.flush(gl, &hint, [0.7, 0.75, 0.85, 0.55]);
        if let Some((name, text, shown, complete)) = line {
            let (px, py, pw, ph) = (w * 0.10, h * 0.70, w * 0.80, h * 0.155);
            let mut panel = Batch::new(w, h);
            panel.rect(px, py, pw, ph);
            self.flush(gl, &panel, [0.05, 0.07, 0.14, 0.90]);
            let mut edge = Batch::new(w, h);
            edge.line(px, py, px + pw, py, 1.0);
            edge.line(px, py + ph, px + pw, py + ph, 1.0);
            edge.line(px, py, px, py + ph, 1.0);
            edge.line(px + pw, py, px + pw, py + ph, 1.0);
            self.flush(gl, &edge, [0.32, 0.42, 0.62, 0.95]);
            let mut nm = Batch::new(w, h);
            nm.text(px + 18.0, py + 12.0, 15.0, name, 1.0);
            self.flush(gl, &nm, [0.70, 0.95, 1.0, 1.0]);
            // typewriter text, word-wrapped to the box
            let typed: String = text.chars().take(shown).collect();
            let th = (h * 0.032).clamp(16.0, 26.0);
            let mut lines: Vec<String> = vec![String::new()];
            for word in typed.split(' ') {
                let cur = lines.last().cloned().unwrap_or_default();
                let candidate = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                if Batch::text_width(&candidate, th) > pw - 36.0 && !cur.is_empty() {
                    lines.push(word.to_string());
                } else if let Some(l) = lines.last_mut() {
                    *l = candidate;
                }
            }
            let mut tb = Batch::new(w, h);
            for (i, l) in lines.iter().enumerate() {
                tb.text(px + 18.0, py + 40.0 + i as f32 * (th * 1.35), th, l, 1.0);
            }
            self.flush(gl, &tb, [0.93, 0.95, 0.99, 1.0]);
            if complete && (t * 2.0) as i32 % 2 == 0 {
                let mut go = Batch::new(w, h);
                go.text(px + pw - 40.0, py + ph - 26.0, 14.0, ">", 1.5);
                self.flush(gl, &go, [0.70, 0.95, 1.0, 0.95]);
            }
        }
        unsafe {
            gl.disable(glow::BLEND);
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
        }
    }

    /// The title screen (the feature table: "a title screen worth a trailer shot"): the scene stays clear on the right, where the camera
    /// orbits the bot; a soft dark gradient on the left carries the logo, the tagline and the menu. Eases in like every page.
    fn draw_splash(&self, gl: &glow::Context, w: f32, h: f32, m: &crate::menu::MenuView, acc: [f32; 3]) {
        let with = |c: [f32; 3], a: f32| [c[0], c[1], c[2], a];
        let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
        let k = ease(m.age / 0.6);
        // the left-hand shade: strips that fade out toward the middle of the screen
        let strips = 96;
        let shade_w = (w * 0.52).max(420.0);
        for i in 0..strips {
            // whole-pixel edges that meet exactly: overlapping strips would leave darker seams
            let x0 = (shade_w * i as f32 / strips as f32).round();
            let x1 = (shade_w * (i + 1) as f32 / strips as f32).round();
            let a = 0.78 * (1.0 - i as f32 / strips as f32).powf(1.4);
            let mut b = Batch::new(w, h);
            b.rect(x0, 0.0, x1 - x0, h);
            self.flush(gl, &b, [0.02, 0.03, 0.07, a * k]);
        }
        // a thin bar along the bottom for the hint, like a film's letterbox
        let mut bar = Batch::new(w, h);
        bar.rect(0.0, h - 34.0, w, 34.0);
        self.flush(gl, &bar, [0.0, 0.0, 0.0, 0.55 * k]);
        let x = (w * 0.07).max(36.0);
        let logo_h = (h * 0.11).clamp(44.0, 96.0);
        let y0 = h * 0.18 + (1.0 - k) * 30.0;
        // the logo: a drop shadow, a warm glow behind (two wider, fainter passes), then the letters
        for (dx, dy, thick, col) in [
            (4.0, 5.0, 6.0, [0.0, 0.0, 0.0, 0.6 * k]),
            (0.0, 0.0, 14.0, [1.0, 0.55, 0.10, 0.08 * k]),
            (0.0, 0.0, 9.0, [1.0, 0.65, 0.15, 0.20 * k]),
            (0.0, 0.0, 5.5, with(acc, k)),
        ] {
            let mut t = Batch::new(w, h);
            t.text(x + dx, y0 + dy, logo_h, &m.title, thick);
            self.flush(gl, &t, col);
        }
        let tag = "A TOY-TABLE WAR IN THE BACK OF A GAME SHOP";
        let mut tl = Batch::new(w, h);
        tl.text(x + 4.0, y0 + logo_h * 1.25, (logo_h * 0.2).clamp(11.0, 16.0), tag, 1.0);
        self.flush(gl, &tl, [0.85, 0.88, 0.95, 0.9 * k]);
        // the menu: plain rows, the selected one marked by an amber bar and a nudge to the right
        let (row_h, size) = (34.0, 15.0);
        let mut y = y0 + logo_h * 1.25 + 56.0;
        for (i, (label, _, sel)) in m.rows.iter().enumerate() {
            let appear = ease((m.age - 0.15 - i as f32 * 0.06) / 0.3);
            let nudge = if *sel { 14.0 * if m.sel_age < 0.12 { m.sel_age / 0.12 } else { 1.0 } } else { 0.0 };
            if *sel {
                let mut b = Batch::new(w, h);
                b.rect(x, y + 4.0, 5.0, row_h - 10.0);
                self.flush(gl, &b, with(acc, appear));
            }
            let mut l = Batch::new(w, h);
            l.text(x + 16.0 + nudge - (1.0 - appear) * 20.0, y + 9.0, size, label, if *sel { 1.6 } else { 1.0 });
            self.flush(gl, &l, if *sel { with(acc, appear) } else { [0.82, 0.86, 0.95, 0.85 * appear] });
            y += row_h;
        }
        // the note for the selected row (the tagline already says what the game is)
        if !m.note.is_empty() && m.note != tag {
            let mut n = Batch::new(w, h);
            n.text(x + 16.0, y + 12.0, 11.0, &m.note, 1.0);
            self.flush(gl, &n, [0.6, 0.9, 0.6, 0.95 * k]);
        }
        let mut hint = Batch::new(w, h);
        hint.text(x, h - 22.0, 10.0, &m.hint, 1.0);
        self.flush(gl, &hint, [0.6, 0.66, 0.8, 0.9 * k]);
    }

    /// Hit-test a `MenuView` in logical HUD coordinates (`w`, `h`), returning `(row_index, x_fraction)` if over a row.
    pub fn menu_hit(w: f32, h: f32, m: &crate::menu::MenuView, [mx, my]: [f32; 2]) -> Option<(usize, f32)> {
        if m.rows.is_empty() {
            return None;
        }
        if m.splash {
            let x = (w * 0.07).max(36.0);
            let rw = (w * 0.45).max(360.0);
            let logo_h = (h * 0.11).clamp(44.0, 96.0);
            let y_start = h * 0.18 + logo_h * 1.25 + 56.0;
            let row_h = 34.0;
            if mx >= x && mx <= x + rw && my >= y_start {
                let idx = ((my - y_start) / row_h) as usize;
                if idx < m.rows.len() {
                    return Some((idx, ((mx - x) / rw).clamp(0.0, 1.0)));
                }
            }
            None
        } else {
            let (pw, row_h) = (560.0f32.min(w - 40.0), 30.0);
            let px = (w - pw) * 0.5;
            let y_start = (h - (m.rows.len() as f32 * row_h + 130.0)).max(20.0) * 0.5 + 52.0;
            if mx >= px && mx <= px + pw && my >= y_start {
                let idx = ((my - y_start) / row_h) as usize;
                if idx < m.rows.len() {
                    return Some((idx, ((mx - px) / pw).clamp(0.0, 1.0)));
                }
            }
            None
        }
    }

    pub fn draw(&self, gl: &glow::Context, w: f32, h: f32, f: &HudFrame) {
        let (acc, sec) = (f.theme.accent(), f.theme.secondary());
        let with = |c: [f32; 3], a: f32| [c[0], c[1], c[2], a];
        unsafe {
            gl.disable(glow::DEPTH_TEST);
            gl.disable(glow::CULL_FACE);
            gl.enable(glow::BLEND);
            gl.blend_func(glow::SRC_ALPHA, glow::ONE_MINUS_SRC_ALPHA);
            gl.use_program(Some(self.prog));
            gl.bind_vertex_array(Some(self.vao));
        }
        if f.cockpit {
            // A plain dark canopy frame: top and bottom bars, side pillars, a thin highlight along the inner edge.
            let mut b = Batch::new(w, h);
            b.rect(0.0, 0.0, w, h * 0.10);
            b.rect(0.0, h * 0.82, w, h * 0.18);
            b.rect(0.0, 0.0, w * 0.06, h);
            b.rect(w * 0.94, 0.0, w * 0.06, h);
            self.flush(gl, &b, [0.10, 0.11, 0.13, 0.96]);
            let mut e = Batch::new(w, h);
            e.line(w * 0.06, h * 0.10, w * 0.94, h * 0.10, 1.0);
            e.line(w * 0.06, h * 0.82, w * 0.94, h * 0.82, 1.0);
            self.flush(gl, &e, [0.45, 0.55, 0.65, 0.9]);
        }
        if let Some([x, y, iw, ih]) = f.inset {
            // Hairline frame and a fine crosshair for the zoom lens (very light line weight).
            let mut edge = Batch::new(w, h);
            edge.line(x, y, x + iw, y, 1.0);
            edge.line(x, y + ih, x + iw, y + ih, 1.0);
            edge.line(x, y, x, y + ih, 1.0);
            edge.line(x + iw, y, x + iw, y + ih, 1.0);
            self.flush(gl, &edge, with(acc, 0.75));
            let (cx, cy) = (x + iw * 0.5, y + ih * 0.5);
            let mut cross = Batch::new(w, h);
            cross.line(cx - 14.0, cy, cx - 4.0, cy, 1.0);
            cross.line(cx + 4.0, cy, cx + 14.0, cy, 1.0);
            cross.line(cx, cy - 14.0, cx, cy - 4.0, 1.0);
            cross.line(cx, cy + 4.0, cx, cy + 14.0, 1.0);
            self.flush(gl, &cross, with(acc, 0.85));
        }
        if let Some((title, prompt)) = &f.banner {
            // Centre-screen message: a dark backing strip, the title big and the prompt below it, with a hint line at the bottom.
            let (th, ph) = (34.0, 20.0);
            let (tw, pw) = (Batch::text_width(title, th), Batch::text_width(prompt, ph));
            let bw = tw.max(pw) + 80.0;
            let (bx, by) = (w * 0.5 - bw * 0.5, h * 0.74);
            let mut back = Batch::new(w, h);
            back.rect(bx, by - 18.0, bw, th + ph + 52.0);
            self.flush(gl, &back, [0.06, 0.07, 0.09, 0.62]);
            let mut t = Batch::new(w, h);
            t.text(w * 0.5 - tw * 0.5, by, th, title, 2.0);
            self.flush(gl, &t, with(acc, 0.95));
            let mut p = Batch::new(w, h);
            p.text(w * 0.5 - pw * 0.5, by + th + 22.0, ph, prompt, 1.5);
            self.flush(gl, &p, with(sec, 0.95));
            // Controls cheat sheet along the bottom.
            // the garage editor shows its own keys in its panel; the drive cheat sheet would contradict them (left click places, it does not fire)
            let drive_hints = [
                "W S ENGINE POWER   A D STRAFE   Q E TURN LEGS   SHIFT JUMPJETS   MOUSE AIM   LEFT CLICK FIRE   RIGHT CLICK ZOOM   1 2 3 4 WEAPONS",
                "X STOP   K CAMERA   TAB GARAGE VIEW   F1 FREE CAM   F2 MOUSE   ESC QUIT",
            ];
            let editor_hints = ["A D SWING THE VIEW   ENTER START THE WAVE (BETWEEN WAVES)   TAB LEAVE THE GARAGE VIEW   ESC QUIT"];
            let hints: &[&str] = if f.garage_panel.is_some() { &editor_hints } else { &drive_hints };
            for (i, hint) in hints.iter().enumerate() {
                let hw = Batch::text_width(hint, 11.0);
                let mut hb = Batch::new(w, h);
                hb.text(w * 0.5 - hw * 0.5, h - 44.0 + i as f32 * 18.0, 11.0, hint, 1.0);
                self.flush(gl, &hb, with(acc, 0.7));
            }
        }
        if f.show_reticle && f.hit_marker.0 > 0.01 {
            // four short ticks leaning out from the centre of the aim (P3.7), tuned by the report (item 12): each pops from 1.3x to its size in
            // 60 ms; a kill is an X half again as big, red, held 300 ms before it fades; all of it scales with the screen
            let (k, kill) = f.hit_marker;
            let age = (1.0 - k) * if kill { 0.45 } else { 0.2 };
            let res = (h / 768.0).clamp(0.75, 2.0);
            let pop = if age < 0.06 { 1.3 - 0.3 * age / 0.06 } else { 1.0 };
            let size = res * pop * if kill { 1.5 } else { 1.0 };
            let alpha = if kill {
                if age < 0.3 {
                    1.0
                } else {
                    1.0 - (age - 0.3) / 0.15
                }
            } else if age < 0.1 {
                1.0
            } else {
                1.0 - (age - 0.1) / 0.1
            };
            let [cx, cy] = f.aim_px.unwrap_or([w * 0.5, h * 0.5]);
            let (near, far) = (6.0 * size, 15.0 * size);
            let mut m = Batch::new(w, h);
            for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                m.line(cx + sx * near * 0.7, cy + sy * near * 0.7, cx + sx * far * 0.7, cy + sy * far * 0.7, (if kill { 3.0 } else { 2.0 }) * res);
            }
            self.flush(gl, &m, if kill { [1.0, 0.35, 0.30, alpha.clamp(0.0, 1.0)] } else { [1.0, 1.0, 1.0, alpha.clamp(0.0, 1.0) * 0.9] });
        }
        if let (true, Some(g)) = (f.show_reticle, f.game) {
            // Integrity bar (top left): a hairline frame with a fill that turns red when the core is in danger.
            let mut frame = Batch::new(w, h);
            let (bx, by, bw, bh) = (24.0, 24.0, 230.0, 9.0);
            frame.line(bx, by, bx + bw, by, 1.0);
            frame.line(bx, by + bh, bx + bw, by + bh, 1.0);
            frame.line(bx, by, bx, by + bh, 1.0);
            frame.line(bx + bw, by, bx + bw, by + bh, 1.0);
            self.flush(gl, &frame, with(acc, 0.7));
            let mut fill = Batch::new(w, h);
            fill.rect(bx + 2.0, by + 2.0, (bw - 4.0) * g.integrity.clamp(0.0, 1.0), bh - 4.0);
            self.flush(gl, &fill, if g.integrity < 0.35 { [1.0, 0.30, 0.25, 0.85] } else { with(acc, 0.5) });
            if let Some(sh) = g.shield {
                let mut bar = Batch::new(w, h);
                bar.rect(bx, by + 12.0, bw * sh.clamp(0.0, 1.0), 4.0);
                self.flush(gl, &bar, [0.35, 0.65, 1.0, 0.85]);
            }
            if let Some(l) = &f.run_label {
                let mut rl = Batch::new(w, h);
                rl.text(bx, 8.0, 9.0, l, 1.0);
                self.flush(gl, &rl, with(sec, 0.9));
            }
            // buff chips (top left, under the integrity bar) and the capture readout while standing in a ring
            let mut cy = 46.0;
            for (label, col, left, full) in &f.chips {
                let text = format!("{label}  {:.0}S", left.ceil());
                let tw = Batch::text_width(&text, 11.0) + 20.0;
                let mut back = Batch::new(w, h);
                back.rect(24.0, cy, tw, 22.0);
                self.flush(gl, &back, [0.05, 0.07, 0.14, 0.82]);
                let mut bar = Batch::new(w, h);
                bar.rect(24.0, cy + 19.0, tw * (left / full).clamp(0.0, 1.0), 3.0);
                self.flush(gl, &bar, [col[0], col[1], col[2], 0.95]);
                let mut t = Batch::new(w, h);
                t.text(34.0, cy + 5.0, 11.0, &text, 1.0);
                self.flush(gl, &t, [col[0], col[1], col[2], 0.98]);
                cy += 28.0;
            }
            if !f.loot.controls_card.is_empty() && f.garage_panel.is_none() && f.menu.is_none() {
                let card_y = cy.max(60.0);
                let mut max_w = Batch::text_width("CONTROLS (F10: HIDE)", 10.0);
                for line in &f.loot.controls_card {
                    max_w = max_w.max(Batch::text_width(line, 10.0));
                }
                let cw = max_w + 20.0;
                let ch = 24.0 + f.loot.controls_card.len() as f32 * 14.0;
                let mut back = Batch::new(w, h);
                back.rect(24.0, card_y, cw, ch);
                self.flush(gl, &back, [0.05, 0.08, 0.14, 0.80]);
                let mut hdr = Batch::new(w, h);
                hdr.text(34.0, card_y + 5.0, 10.0, "CONTROLS (F10: HIDE)", 1.0);
                self.flush(gl, &hdr, with(acc, 0.95));
                for (i, line) in f.loot.controls_card.iter().enumerate() {
                    let mut lt = Batch::new(w, h);
                    lt.text(34.0, card_y + 20.0 + i as f32 * 14.0, 10.0, line, 1.0);
                    self.flush(gl, &lt, [0.90, 0.95, 1.0, 0.95]);
                }
            }
            if let Some((label, col, p)) = &f.capture {
                let (bw, bx, by) = (320.0, w * 0.5 - 160.0, h - 120.0);
                let mut back = Batch::new(w, h);
                back.rect(bx, by, bw, 34.0);
                self.flush(gl, &back, [0.05, 0.07, 0.14, 0.85]);
                let mut fill = Batch::new(w, h);
                fill.rect(bx + 3.0, by + 24.0, (bw - 6.0) * p.clamp(0.0, 1.0), 7.0);
                self.flush(gl, &fill, [col[0], col[1], col[2], 0.95]);
                let mut t = Batch::new(w, h);
                t.text(bx + 12.0, by + 6.0, 12.0, label, 1.0);
                self.flush(gl, &t, [col[0], col[1], col[2], 0.98]);
            }
            // Lives (top centre, left of the wave number) and the reboot countdown while the core is down.
            if g.lives > 0 {
                let mut lv = Batch::new(w, h);
                let t = format!("LIVES {}", g.lives);
                lv.text(w * 0.5 - 130.0 - Batch::text_width(&t, 12.0) * 0.5, 22.0, 12.0, &t, 1.0);
                self.flush(gl, &lv, if g.lives == 1 { [1.0, 0.30, 0.25, 0.9] } else { with(sec, 0.9) });
            }
            if g.reboot > 0.0 {
                let t = format!("CORE REBOOTING  {:.1}", g.reboot);
                let mut rb = Batch::new(w, h);
                rb.text(w * 0.5 - Batch::text_width(&t, 18.0) * 0.5, h * 0.4, 18.0, &t, 1.5);
                self.flush(gl, &rb, [1.0, 0.72, 0.20, 0.95]);
            }
            // Damage paper doll (left, middle): one box per region, green to red as it is shot away, grey when lost.
            let (dx, dy, k) = (24.0, h * 0.5 - 40.0, 0.9);
            for (i, bx, by, bw, bh) in DOLL_BOXES {
                let c = doll_rgb(g.regions[i]);
                let mut frame = Batch::new(w, h);
                let (x0, y0, x1, y1) = (dx + bx * k, dy + by * k, dx + (bx + bw) * k, dy + (by + bh) * k);
                for (a, b, c2, d) in [(x0, y0, x1, y0), (x0, y1, x1, y1), (x0, y0, x0, y1), (x1, y0, x1, y1)] {
                    frame.line(a, b, c2, d, 1.0);
                }
                self.flush(gl, &frame, [c[0], c[1], c[2], 0.9]);
                let mut fill = Batch::new(w, h);
                let fh = (y1 - y0 - 3.0) * g.regions[i].clamp(0.0, 1.0);
                fill.rect(x0 + 1.5, y1 - 1.5 - fh, x1 - x0 - 3.0, fh);
                self.flush(gl, &fill, [c[0], c[1], c[2], 0.55]);
            }
            // Wave number (top centre, large), enemies left under it with a small marker, score (top right).
            let digit_w = |h: f32, n: u32| -> f32 { n.to_string().len() as f32 * (h * 0.85) - h * 0.35 };
            let mut wave = Batch::new(w, h);
            let wh = 26.0;
            wave.number(w * 0.5 - digit_w(wh, g.wave) * 0.5, 16.0, wh, g.wave as i32, 1.0);
            self.flush(gl, &wave, with(acc, 0.9));
            let mut en = Batch::new(w, h);
            let eh = 14.0;
            let ex = w * 0.5 - digit_w(eh, g.enemies) * 0.5 + 8.0;
            en.number(ex, 56.0, eh, g.enemies as i32, 1.0);
            self.flush(gl, &en, with(sec, 0.9));
            let mut marker = Batch::new(w, h);
            marker.rect(ex - 16.0, 59.0, 7.0, 7.0);
            self.flush(gl, &marker, [1.0, 0.35, 0.30, 0.9]);
            if let Some((name, blurb)) = g.rule {
                let card = format!("HOUSE RULE: {name}");
                let mut r = Batch::new(w, h);
                r.text(w * 0.5 - Batch::text_width(&card, 13.0) * 0.5, 84.0, 13.0, &card, 1.0);
                self.flush(gl, &r, with(acc, 0.95));
                let mut b = Batch::new(w, h);
                b.text(w * 0.5 - Batch::text_width(blurb, 11.0) * 0.5, 104.0, 11.0, blurb, 1.0);
                self.flush(gl, &b, with(sec, 0.8));
            }
            let mut sc = Batch::new(w, h);
            let sh = 16.0;
            sc.number(w - 24.0 - digit_w(sh, g.score), 20.0, sh, g.score as i32, 1.0);
            self.flush(gl, &sc, with(acc, 0.75));
        }
        if let (true, Some(m)) = (f.show_reticle || f.carrier_bar.is_some(), &f.minimap) {
            // Minimap (top right, under the score): the table from above, north up.
            let [mx, my, sz, _] = minimap_rect(w);
            let (sx, sy) = (sz / (m.half[0] * 2.0).max(1.0), sz / (m.half[1] * 2.0).max(1.0));
            let at = |x: f32, z: f32| (mx + sz * 0.5 + x * sx, my + sz * 0.5 + z * sy);
            let mut back = Batch::new(w, h);
            back.rect(mx, my, sz, sz);
            self.flush(gl, &back, [0.04, 0.06, 0.12, 0.6]);
            let mut frame = Batch::new(w, h);
            for (a, b, c, d) in [(mx, my, mx + sz, my), (mx, my + sz, mx + sz, my + sz), (mx, my, mx, my + sz), (mx + sz, my, mx + sz, my + sz)] {
                frame.line(a, b, c, d, 1.0);
            }
            self.flush(gl, &frame, with(acc, 0.7));
            for (c, r, col, p) in &m.zones {
                let (zx, zy) = at(c[0], c[1]);
                let mut ring = Batch::new(w, h);
                ring.ring(zx, zy, (r * sx).max(3.0), 1.5, 20);
                self.flush(gl, &ring, [col[0], col[1], col[2], 0.55 + 0.4 * p]);
            }
            for (c, lava, hot) in &m.vents {
                let (vx, vy) = at(c[0], c[1]);
                let mut vd = Batch::new(w, h);
                vd.rect(vx - 2.0, vy - 2.0, 4.0, 4.0);
                let col = if *lava { [1.0, 0.5, 0.15] } else { [0.8, 0.92, 1.0] };
                self.flush(gl, &vd, [col[0], col[1], col[2], if *hot { 1.0 } else { 0.45 }]);
            }
            if let Some(c) = m.marker {
                let (kx, ky) = at(c[0], c[1]);
                let (kx, ky) = (kx.clamp(mx + 4.0, mx + sz - 4.0), ky.clamp(my + 4.0, my + sz - 4.0));
                let mut mk = Batch::new(w, h);
                mk.ring(kx, ky, 5.0, 2.0, 12);
                self.flush(gl, &mk, [0.2, 1.0, 0.4, 1.0]);
            }
            let mut own = Batch::new(w, h);
            for p in &m.friends {
                let (x, y) = at(p[0], p[1]);
                own.rect(x - 2.0, y - 2.0, 4.0, 4.0);
            }
            self.flush(gl, &own, [0.35, 0.8, 1.0, 1.0]);
            let mut dots = Batch::new(w, h);
            for e in &m.enemies {
                let (ex, ey) = at(e[0], e[1]);
                if ex > mx && ex < mx + sz && ey > my && ey < my + sz {
                    dots.rect(ex - 1.5, ey - 1.5, 3.0, 3.0);
                }
            }
            self.flush(gl, &dots, [1.0, 0.35, 0.30, 0.9]);
            let (px, py) = at(m.player[0], m.player[1]);
            let (sn, cs) = m.player[2].sin_cos();
            let mut me = Batch::new(w, h);
            me.rect(px - 2.5, py - 2.5, 5.0, 5.0);
            me.line(px, py, px + sn * 9.0, py - cs * 9.0, 1.5);
            self.flush(gl, &me, [0.95, 0.95, 1.0, 0.95]);
        }
        if let (true, Some(x)) = (f.show_reticle, f.extract) {
            let green = [0.2, 1.0, 0.4, 0.95];
            let text = match x.arrow {
                None => format!("EXTRACTION IN {:.0}S", x.left.ceil()),
                Some((_, _, d, _)) if x.optional => format!("GARAGE EXIT (OPTIONAL): {:.0} M", d),
                Some((_, _, d, _)) => format!("EXTRACT: {:.0} M", d),
            };
            let mut t = Batch::new(w, h);
            t.text(w * 0.5 - Batch::text_width(&text, 13.0) * 0.5, 128.0, 13.0, &text, 1.0);
            self.flush(gl, &t, if x.arrow.is_some() { green } else { with(acc, 0.85) });
            if let Some(([ax, ay], ang, _, onscreen)) = x.arrow {
                let mut a = Batch::new(w, h);
                if onscreen {
                    // a green chevron over the marker
                    a.line(ax - 14.0, ay - 30.0, ax, ay - 12.0, 3.0);
                    a.line(ax + 14.0, ay - 30.0, ax, ay - 12.0, 3.0);
                } else {
                    let (c, s) = (ang.cos(), ang.sin());
                    let (tx, ty) = (ax + c * 16.0, ay + s * 16.0);
                    a.line(ax - c * 16.0, ay - s * 16.0, tx, ty, 3.0);
                    a.line(tx, ty, tx - (c * 0.8 - s * 0.6) * 14.0, ty - (s * 0.8 + c * 0.6) * 14.0, 3.0);
                    a.line(tx, ty, tx - (c * 0.8 + s * 0.6) * 14.0, ty - (s * 0.8 - c * 0.6) * 14.0, 3.0);
                }
                self.flush(gl, &a, green);
            }
        }
        if let (true, Some(fuel)) = (f.show_reticle, f.fuel) {
            // Jumpjet fuel: a hairline vertical bar beside the throttle gauge, turning red when nearly empty.
            let (fx, fh) = (34.0 + 84.0, 130.0);
            let fy = h - 46.0 - fh;
            let mut frame = Batch::new(w, h);
            for (x0, y0, x1, y1) in [(fx, fy, fx, fy + fh), (fx + 9.0, fy, fx + 9.0, fy + fh), (fx, fy, fx + 9.0, fy), (fx, fy + fh, fx + 9.0, fy + fh)] {
                frame.line(x0, y0, x1, y1, 1.0);
            }
            self.flush(gl, &frame, with(acc, 0.7));
            let mut fill = Batch::new(w, h);
            let fh2 = (fh - 4.0) * fuel.clamp(0.0, 1.0);
            fill.rect(fx + 2.0, fy + fh - 2.0 - fh2, 5.0, fh2);
            self.flush(gl, &fill, if fuel < 0.2 { [1.0, 0.30, 0.25, 0.85] } else { with(acc, 0.5) });
            let mut ic = Batch::new(w, h);
            ic.text(fx - 1.0, fy + fh + 6.0, 10.0, "JET", 1.0);
            self.flush(gl, &ic, with(acc, 0.7));
        }
        if let (true, Some((lever, speed))) = (f.show_reticle, f.gauge) {
            // Hairline throttle gauge, bottom left: the filled bar is the engine-power setting from the zero line, the long tick is actual speed.
            let (gx, gh) = (34.0, 130.0);
            let gy = h - 46.0 - gh;
            let (lo, hi) = (-0.4f32, 1.0f32);
            let at = |v: f32| gy + gh - (v.clamp(lo, hi) - lo) / (hi - lo) * gh;
            let mut frame = Batch::new(w, h);
            frame.line(gx, gy, gx, gy + gh, 1.0);
            frame.line(gx + 12.0, gy, gx + 12.0, gy + gh, 1.0);
            frame.line(gx, gy, gx + 12.0, gy, 1.0);
            frame.line(gx, gy + gh, gx + 12.0, gy + gh, 1.0);
            frame.line(gx - 5.0, at(0.0), gx + 17.0, at(0.0), 1.0);
            self.flush(gl, &frame, with(acc, 0.7));
            let mut fill = Batch::new(w, h);
            let (y0, y1) = (at(0.0), at(lever));
            fill.rect(gx + 2.0, y0.min(y1), 8.0, (y0 - y1).abs().max(1.0));
            self.flush(gl, &fill, with(acc, 0.4));
            let mut tick = Batch::new(w, h);
            tick.line(gx - 7.0, at(speed), gx + 19.0, at(speed), 1.0);
            self.flush(gl, &tick, with(sec, 0.9));
            // Numbers: engine power (percent) beside the setting mark, actual speed (km/h) under the gauge in the contrasting colour.
            let mut pw = Batch::new(w, h);
            pw.number(gx + 24.0, at(lever) - 7.0, 14.0, (lever * 100.0).round() as i32, 1.0);
            self.flush(gl, &pw, with(acc, 0.9));
            let mut sp = Batch::new(w, h);
            sp.number(gx - 2.0, gy + gh + 10.0, 14.0, (speed * pixbots_sim::MAX_SPEED * 3.6).round() as i32, 1.0);
            self.flush(gl, &sp, with(sec, 0.9));
        }
        if let Some((text, alpha)) = &f.note {
            let (px, py, pw) = (24.0, 74.0, (w * 0.30).clamp(280.0, 420.0));
            let th = 14.0;
            let mut lines: Vec<String> = vec![String::new()];
            for word in text.split(' ') {
                let cur = lines.last().cloned().unwrap_or_default();
                let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                if Batch::text_width(&cand, th) > pw - 28.0 && !cur.is_empty() {
                    lines.push(word.to_string());
                } else if let Some(l) = lines.last_mut() {
                    *l = cand;
                }
            }
            let ph = 40.0 + lines.len() as f32 * th * 1.4;
            let mut paper = Batch::new(w, h);
            paper.rect(px, py, pw, ph);
            self.flush(gl, &paper, [0.98, 0.92, 0.52, 0.96 * alpha]);
            let mut tape = Batch::new(w, h);
            tape.rect(px + pw * 0.5 - 24.0, py - 6.0, 48.0, 12.0);
            self.flush(gl, &tape, [0.85, 0.85, 0.80, 0.8 * alpha]);
            let mut who = Batch::new(w, h);
            who.text(px + 14.0, py + 12.0, 12.0, "FRANK", 1.0);
            self.flush(gl, &who, [0.55, 0.30, 0.10, *alpha]);
            let mut ink = Batch::new(w, h);
            for (i, l) in lines.iter().enumerate() {
                ink.text(px + 14.0, py + 32.0 + i as f32 * th * 1.4, th, l, 1.0);
            }
            self.flush(gl, &ink, [0.16, 0.12, 0.06, *alpha]);
        }
        let splash = f.menu.as_ref().is_some_and(|m| m.splash);
        if let Some((tiles, parts)) = f.loot.haul.filter(|_| !splash) {
            let label = format!("HAUL  {tiles} TILES  {parts} PARTS");
            let mut b = Batch::new(w, h);
            b.text(w - 24.0 - Batch::text_width(&label, 12.0), 22.0, 12.0, &label, 1.0);
            self.flush(gl, &b, with(sec, 0.75));
        }
        for (i, (text, rarity, age)) in f.loot.toasts.iter().enumerate() {
            let fade = (1.0 - (age - 3.0).max(0.0) / 1.5).clamp(0.0, 1.0);
            let slide = (1.0 - (age / 0.18).min(1.0)) * 24.0;
            let list_h = if f.show_reticle && !f.fire_groups.is_empty() { f.fire_groups.len() as f32 * 17.0 + 12.0 } else { 0.0 };
            let top = if f.minimap.is_some() { 208.0 } else { 46.0 };
            let (th, y) = (13.0, top + list_h + i as f32 * 20.0);
            let x = w - 24.0 - Batch::text_width(text, th) + slide;
            let mut chip = Batch::new(w, h);
            chip.rect(x - 14.0, y - 3.0, 8.0, th + 6.0);
            self.flush(gl, &chip, {
                let c = rarity_rgb(*rarity);
                [c[0], c[1], c[2], 0.95 * fade]
            });
            let mut b = Batch::new(w, h);
            b.text(x, y, th, text, 1.0);
            self.flush(gl, &b, [0.95, 0.96, 0.98, 0.95 * fade]);
        }
        // the Training lesson: a panel on the left under the health bar, the teacher's words, the goal and its bar
        if let Some(ls) = f.loot.lesson.as_ref().filter(|_| !splash) {
            // on the table: left, under the health bar; in the garage: the free space under the haul panel on the right
            let (px, py, pw) = if f.flat.is_some() { (w - 365.0, 470.0f32, 341.0f32) } else { (24.0f32, 64.0f32, 560.0f32) };
            let th = if f.flat.is_some() { 11.0 } else { 13.0 };
            // wrap each line to the panel
            let mut rows: Vec<String> = Vec::new();
            for l in &ls.lines {
                let mut row = String::new();
                for word in l.split_whitespace() {
                    let next = if row.is_empty() { word.to_string() } else { format!("{row} {word}") };
                    if Batch::text_width(&next.to_uppercase(), th) > pw - 28.0 && !row.is_empty() {
                        rows.push(std::mem::take(&mut row));
                        row = word.to_string();
                    } else {
                        row = next;
                    }
                }
                rows.push(row);
            }
            let ph = 40.0 + rows.len() as f32 * th * 1.5 + 44.0 + if ls.done.is_some() { 22.0 } else { 0.0 };
            let mut back = Batch::new(w, h);
            back.rect(px, py, pw, ph);
            self.flush(gl, &back, [0.05, 0.07, 0.14, 0.88]);
            let mut head = Batch::new(w, h);
            head.text(px + 14.0, py + 10.0, 14.0, &format!("{}: {}", ls.teacher, ls.title), 1.1);
            self.flush(gl, &head, with(acc, 0.98));
            for (i, r) in rows.iter().enumerate() {
                let mut b = Batch::new(w, h);
                b.text(px + 14.0, py + 34.0 + i as f32 * th * 1.5, th, &r.to_uppercase(), 1.0);
                self.flush(gl, &b, [0.92, 0.94, 0.98, 0.95]);
            }
            let gy = py + 40.0 + rows.len() as f32 * th * 1.5 + 4.0;
            let mut goal = Batch::new(w, h);
            goal.text(px + 14.0, gy, 12.0, &ls.goal, 1.0);
            self.flush(gl, &goal, if ls.done.is_some() { [0.40, 1.0, 0.50, 0.98] } else { with(sec, 0.95) });
            let mut bar = Batch::new(w, h);
            bar.rect(px + 14.0, gy + 20.0, pw - 28.0, 6.0);
            self.flush(gl, &bar, [0.20, 0.24, 0.34, 0.9]);
            let mut fill = Batch::new(w, h);
            fill.rect(px + 14.0, gy + 20.0, (pw - 28.0) * ls.progress.clamp(0.0, 1.0), 6.0);
            self.flush(gl, &fill, [0.40, 1.0, 0.50, 0.95]);
            if let Some(d) = &ls.done {
                let mut b = Batch::new(w, h);
                b.text(px + 14.0, gy + 34.0, 12.0, d, 1.0);
                self.flush(gl, &b, with(acc, 0.98));
            }
        }
        // the draft: three cards across the middle, each with its rarity's colour bar, and the keys under them
        if !f.loot.draft.is_empty() && !splash {
            let (cw, ch, gap) = (250.0f32, 74.0f32, 22.0f32);
            let n = f.loot.draft.len() as f32;
            let x0 = (w - (cw * n + gap * (n - 1.0))) * 0.5;
            let y0 = h * 0.48; // under the wave report, over the WAVE CLEARED banner
            let mut title = Batch::new(w, h);
            let head = "KEEP ONE: PRESS 1, 2 OR 3";
            title.text((w - Batch::text_width(head, 16.0)) * 0.5, y0 - 30.0, 16.0, head, 1.2);
            self.flush(gl, &title, with(acc, 0.98));
            for (i, (line, rarity)) in f.loot.draft.iter().enumerate() {
                let x = x0 + i as f32 * (cw + gap);
                let mut card = Batch::new(w, h);
                card.rect(x, y0, cw, ch);
                self.flush(gl, &card, [0.05, 0.07, 0.14, 0.90]);
                let c = rarity_rgb(*rarity);
                let mut bar = Batch::new(w, h);
                bar.rect(x, y0, cw, 6.0);
                self.flush(gl, &bar, [c[0], c[1], c[2], 0.95]);
                // "1  RARE AMPLIFIER": the key big, the rarity and the tile under it
                let (key, rest) = line.split_once("  ").unwrap_or(("", line.as_str()));
                let mut k = Batch::new(w, h);
                k.text(x + 14.0, y0 + 18.0, 24.0, key, 1.4);
                self.flush(gl, &k, [c[0], c[1], c[2], 0.98]);
                let (rar, kind) = rest.split_once(' ').unwrap_or(("", rest));
                let mut b = Batch::new(w, h);
                b.text(x + 52.0, y0 + 18.0, 11.0, rar, 1.0);
                self.flush(gl, &b, [c[0], c[1], c[2], 0.95]);
                let max_w = (cw - 64.0).max(20.0);
                let kw = Batch::text_width(kind, 14.0);
                let size = if kw > max_w && kw > 1.0 { (14.0 * max_w / kw).clamp(8.0, 14.0) } else { 14.0 };
                let mut t = Batch::new(w, h);
                t.text(x + 52.0, y0 + 38.0, size, kind, 1.0);
                self.flush(gl, &t, [0.95, 0.96, 0.98, 0.98]);
            }
        }
        if !f.loot.debug.is_empty() {
            let (px, py, pw) = (24.0, 70.0, 390.0);
            let ph = 16.0 + f.loot.debug.len() as f32 * 18.0;
            let mut panel = Batch::new(w, h);
            panel.rect(px, py, pw, ph);
            self.flush(gl, &panel, [0.05, 0.07, 0.14, 0.88]);
            for (i, (line, sel)) in f.loot.debug.iter().enumerate() {
                let mut b = Batch::new(w, h);
                b.text(px + 12.0, py + 10.0 + i as f32 * 18.0, if *sel { 13.0 } else { 11.0 }, line, 1.0);
                self.flush(gl, &b, if *sel { with(acc, 0.98) } else { [0.80, 0.86, 0.94, 0.85] });
            }
        }
        if let Some(fl) = &f.flat {
            // the flat garage: a dim veil over the 3D bot, then the tabs, the grid, the action bar
            let mut veil = Batch::new(w, h);
            veil.rect(fl.region[0], fl.region[1], fl.region[2], fl.region[3]);
            self.flush(gl, &veil, [0.03, 0.04, 0.08, 0.50]); // a 50% panel (the user's spec, P4.7)
            let button = |this: &Self, b: &crate::flat::FlatBtn, size: f32| {
                let [x, y, bw, bh] = b.rect;
                let mut back = Batch::new(w, h);
                back.rect(x, y, bw, bh);
                this.flush(
                    gl,
                    &back,
                    if b.on {
                        with(acc, 0.30)
                    } else if b.hover {
                        [0.22, 0.28, 0.42, 0.95]
                    } else {
                        [0.10, 0.13, 0.22, 0.92]
                    },
                );
                let mut edge = Batch::new(w, h);
                edge.line(x, y, x + bw, y, 1.5);
                edge.line(x, y + bh, x + bw, y + bh, 1.5);
                edge.line(x, y, x, y + bh, 1.5);
                edge.line(x + bw, y, x + bw, y + bh, 1.5);
                this.flush(gl, &edge, if b.on || b.hover { with(acc, 0.9) } else { [0.35, 0.42, 0.58, 0.8] });
                let mut t = Batch::new(w, h);
                let max_w = (bw - 10.0).max(10.0);
                let tw = Batch::text_width(&b.label, size);
                let fit = if tw > max_w && tw > 1.0 { (size * max_w / tw).max(7.0) } else { size };
                let fw = Batch::text_width(&b.label, fit);
                t.text(x + ((bw - fw) * 0.5).max(4.0), y + (bh - fit) * 0.5, fit, &b.label, 1.0);
                this.flush(gl, &t, if b.on || b.hover { with(acc, 0.98) } else { [0.82, 0.88, 0.96, 0.92] });
            };
            for t in &fl.tabs {
                button(self, t, 12.0);
            }
            let mut title = Batch::new(w, h);
            title.text(18.0, 56.0, 13.0, &fl.title, 1.0);
            self.flush(gl, &title, with(sec, 0.85));
            for hx in &fl.hexes {
                let (cx, cy) = (hx.c[0], hx.c[1]);
                let mut fill = Batch::new(w, h);
                fill.hex(cx, cy, hx.r);
                // half see-through (the user's garage spec, P4.7): the bot turns slowly behind the grid
                self.flush(gl, &fill, [hx.fill[0], hx.fill[1], hx.fill[2], if hx.empty { 0.28 } else { 0.42 }]);
                let mut rim = Batch::new(w, h);
                rim.hex_outline(
                    cx,
                    cy,
                    hx.r,
                    if hx.hover {
                        4.0
                    } else if hx.empty {
                        1.5
                    } else {
                        3.0
                    },
                );
                self.flush(gl, &rim, if hx.hover { [1.0, 1.0, 1.0, 1.0] } else { [hx.rim[0], hx.rim[1], hx.rim[2], 0.95] });
                if hx.broken {
                    let mut ring = Batch::new(w, h);
                    ring.hex_outline(cx, cy, hx.r * 1.08, 5.0);
                    self.flush(gl, &ring, [1.0, 0.22, 0.18, 1.0]);
                }
                for &d in &hx.ticks {
                    let a = (60.0 * d as f32).to_radians();
                    let mut tick = Batch::new(w, h);
                    tick.line(cx + a.cos() * hx.r * 0.45, cy + a.sin() * hx.r * 0.45, cx + a.cos() * hx.r * 0.9, cy + a.sin() * hx.r * 0.9, 3.0);
                    self.flush(gl, &tick, [1.0, 0.95, 0.6, 0.95]);
                }
                if hx.picked {
                    let mut pk = Batch::new(w, h);
                    pk.hex_outline(cx, cy, hx.r + 3.0, 3.0);
                    self.flush(gl, &pk, [0.35, 1.0, 0.45, 1.0]);
                }
                if let Some(icon) = hx.glyph.as_deref().and_then(tile_icon) {
                    let k = hx.r * 0.55;
                    let mut ic = Batch::new(w, h);
                    for line in icon {
                        for seg in line.windows(2) {
                            ic.line(cx + seg[0].0 * k, cy + seg[0].1 * k, cx + seg[1].0 * k, cy + seg[1].1 * k, (hx.r * 0.08).max(2.0));
                        }
                    }
                    self.flush(gl, &ic, [1.0, 0.78, 0.15, 0.98]);
                } else if let Some(name) = hx.glyph.as_deref() {
                    let label = crate::flat::short_name(name);
                    let size = (hx.r * 0.34).clamp(8.0, 15.0);
                    let tw = Batch::text_width(&label, size);
                    let size = if tw > hx.r * 1.5 { size * hx.r * 1.5 / tw } else { size };
                    let mut t = Batch::new(w, h);
                    t.text(cx - Batch::text_width(&label, size) * 0.5, cy - size * 0.5, size, &label, 1.0);
                    self.flush(gl, &t, [1.0, 0.78, 0.15, 0.98]);
                }
                if !hx.label.is_empty() {
                    let size = (hx.r * 0.34).clamp(8.0, 15.0);
                    let tw = Batch::text_width(&hx.label, size);
                    let size = if tw > hx.r * 1.5 { size * hx.r * 1.5 / tw } else { size };
                    let mut t = Batch::new(w, h);
                    t.text(cx - Batch::text_width(&hx.label, size) * 0.5, cy - size * 0.5, size, &hx.label, 1.0);
                    self.flush(gl, &t, if hx.empty { [0.45, 0.85, 0.95, 0.9] } else { [0.05, 0.06, 0.10, 0.98] });
                }
            }
            // static path arrows: yellow, with a head, over the tiles
            if !fl.arrows.is_empty() {
                let mut ar = Batch::new(w, h);
                for (a, b) in &fl.arrows {
                    ar.line(a[0], a[1], b[0], b[1], 2.5);
                    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
                    let len = (dx * dx + dy * dy).sqrt().max(1e-3);
                    let (ux, uy) = (dx / len, dy / len);
                    for sgn in [-1.0f32, 1.0] {
                        ar.line(b[0], b[1], b[0] - ux * 9.0 + -uy * sgn * 5.0, b[1] - uy * 9.0 + ux * sgn * 5.0, 2.5);
                    }
                }
                self.flush(gl, &ar, [1.0, 0.80, 0.12, 0.85]);
            }
            for b in &fl.buttons {
                button(self, b, 11.0);
            }
            for b in &fl.controls {
                button(self, b, 11.0);
            }
            if !fl.coach.is_empty() {
                // the coach: the plain reason the bot is weak, or what to try next, above the action bar (red when something is broken)
                let [cx, cy, cw, ch] = fl.coach_rect;
                let alarm = fl.coach[0].contains("NO ENERGY") || fl.coach[0].contains("NO GUN");
                let mut box_ = Batch::new(w, h);
                box_.rect(cx, cy, cw, ch);
                self.flush(gl, &box_, if alarm { [0.30, 0.07, 0.07, 0.86] } else { [0.05, 0.16, 0.12, 0.86] });
                let mut tag = Batch::new(w, h);
                tag.text(cx + 10.0, cy + 6.0, 10.0, if alarm { "FIX THIS FIRST" } else { "NEXT STEP" }, 1.0);
                self.flush(gl, &tag, if alarm { [1.0, 0.55, 0.5, 1.0] } else { [0.5, 1.0, 0.7, 1.0] });
                let mut y = cy + 20.0;
                for line in &fl.coach {
                    // greedy wrap into the banner
                    let (mut cur, mut rows) = (String::new(), Vec::new());
                    for word in line.split_whitespace() {
                        let cand = if cur.is_empty() { word.to_string() } else { format!("{cur} {word}") };
                        if Batch::text_width(&cand, 10.0) > cw - 24.0 && !cur.is_empty() {
                            rows.push(std::mem::replace(&mut cur, word.to_string()));
                        } else {
                            cur = cand;
                        }
                    }
                    rows.push(cur);
                    for r in rows {
                        if y > cy + ch - 10.0 {
                            break;
                        }
                        let mut tb = Batch::new(w, h);
                        tb.text(cx + 10.0, y, 10.0, &r, 1.0);
                        self.flush(gl, &tb, [0.92, 0.96, 1.0, 0.96]);
                        y += 12.0;
                    }
                }
            }
            if fl.codex && fl.manual_page < crate::manual::count() {
                // the Field Manual: how the grid works and builds to copy, one page at a time
                let page = &crate::manual::PAGES[fl.manual_page];
                let [rx, ry, rw, rh] = fl.region;
                let mut veil = Batch::new(w, h);
                veil.rect(rx, ry, rw, rh);
                self.flush(gl, &veil, [0.03, 0.04, 0.09, 0.95]);
                let mut head = Batch::new(w, h);
                head.text(rx + 30.0, ry + 22.0, 16.0, &format!("FIELD MANUAL: {}", page.title), 1.5);
                head.text(rx + 30.0, ry + 46.0, 10.0, &format!("PAGE {} OF {}   CLICK FOR THE NEXT PAGE", fl.manual_page + 1, crate::manual::count() + 1), 1.0);
                self.flush(gl, &head, [1.0, 0.85, 0.3, 0.98]);
                let width = rw - 60.0;
                let wrap = |text: &str, size: f32| -> Vec<String> {
                    let (mut out, mut line) = (Vec::new(), String::new());
                    for word in text.split_whitespace() {
                        let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                        if Batch::text_width(&cand, size) > width && !line.is_empty() {
                            out.push(std::mem::replace(&mut line, word.to_string()));
                        } else {
                            line = cand;
                        }
                    }
                    out.push(line);
                    out
                };
                let mut y = ry + 82.0;
                for l in wrap(page.intro, 12.0) {
                    let mut tb = Batch::new(w, h);
                    tb.text(rx + 30.0, y, 12.0, &l, 1.0);
                    self.flush(gl, &tb, [0.75, 0.85, 1.0, 1.0]);
                    y += 16.0;
                }
                y += 10.0;
                for item in page.lines {
                    let mut dot = Batch::new(w, h);
                    dot.rect(rx + 30.0, y + 3.0, 5.0, 5.0);
                    self.flush(gl, &dot, [1.0, 0.85, 0.3, 1.0]);
                    for l in wrap(item, 11.0) {
                        let mut tb = Batch::new(w, h);
                        tb.text(rx + 46.0, y, 11.0, &l, 1.0);
                        self.flush(gl, &tb, [0.88, 0.92, 1.0, 0.95]);
                        y += 14.0;
                    }
                    y += 8.0;
                }
                if let Some(b) = &fl.manual_copy {
                    button(self, b, 13.0);
                    let mut note = Batch::new(w, h);
                    note.text(b.rect[0] + b.rect[2] + 16.0, b.rect[1] + 12.0, 10.0, "REPLACES ARMS AND TORSO. OLD TILES GO TO THE HAUL. Z UNDOES.", 1.0);
                    self.flush(gl, &note, [0.6, 0.66, 0.8, 0.95]);
                }
            } else if fl.codex {
                // the Synergy Codex: every element, its colour, and what it does in this game today
                let [rx, ry, rw, rh] = fl.region;
                let mut veil = Batch::new(w, h);
                veil.rect(rx, ry, rw, rh);
                self.flush(gl, &veil, [0.03, 0.04, 0.09, 0.93]);
                let mut head = Batch::new(w, h);
                head.text(rx + 30.0, ry + 22.0, 16.0, "SYNERGY CODEX", 1.5);
                head.text(rx + 30.0, ry + 46.0, 10.0, "CLICK ANYWHERE TO CLOSE", 1.0);
                self.flush(gl, &head, [1.0, 0.85, 0.3, 0.98]);
                let (tx, width) = (rx + 170.0, rw - 170.0 - 30.0);
                let mut y = ry + 78.0;
                for (i, name, text) in crate::codex::ENTRIES {
                    let col = crate::garage::element_rgb(Some(i as u8));
                    let mut sw = Batch::new(w, h);
                    sw.rect(rx + 30.0, y, 6.0, 28.0);
                    self.flush(gl, &sw, [col[0], col[1], col[2], 1.0]);
                    let mut nm = Batch::new(w, h);
                    nm.text(rx + 46.0, y + 2.0, 13.0, name, 1.0);
                    self.flush(gl, &nm, [col[0].max(0.5), col[1].max(0.5), col[2].max(0.5), 1.0]);
                    // greedy word wrap into the column
                    let (mut line, mut n) = (String::new(), 0);
                    for word in text.split_whitespace() {
                        let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                        if Batch::text_width(&cand, 11.0) > width && !line.is_empty() {
                            let mut tb = Batch::new(w, h);
                            tb.text(tx, y + 2.0 + n as f32 * 14.0, 11.0, &line, 1.0);
                            self.flush(gl, &tb, [0.88, 0.92, 1.0, 0.95]);
                            line = word.to_string();
                            n += 1;
                        } else {
                            line = cand;
                        }
                    }
                    let mut tb = Batch::new(w, h);
                    tb.text(tx, y + 2.0 + n as f32 * 14.0, 11.0, &line, 1.0);
                    self.flush(gl, &tb, [0.88, 0.92, 1.0, 0.95]);
                    y += (n as f32 + 1.0) * 14.0 + 12.0;
                }
                y += 4.0;
                for note in crate::codex::NOTES {
                    let mut nb = Batch::new(w, h);
                    nb.text(rx + 30.0, y, 10.0, note, 1.0);
                    self.flush(gl, &nb, [0.6, 0.66, 0.8, 0.95]);
                    y += 16.0;
                }
            }
            if let Some(pv) = &fl.parts {
                // the parts browser: every saved or stock part that fits this slot; a click fits it
                let [rx, ry, rw, rh] = fl.region;
                let mut veil = Batch::new(w, h);
                veil.rect(rx, ry, rw, rh);
                self.flush(gl, &veil, [0.03, 0.04, 0.09, 0.95]);
                let mut head = Batch::new(w, h);
                head.text(rx + 30.0, ry + 22.0, 16.0, &pv.title, 1.5);
                head.text(rx + 30.0, ry + 48.0, 10.0, "CLICK A PART TO FIT IT   SELL A FOUND PART ON THE RIGHT   CLICK ANYWHERE ELSE TO CLOSE   Z UNDOES", 1.0);
                self.flush(gl, &head, [1.0, 0.85, 0.3, 0.98]);
                for b in pv.rows.iter().chain(&pv.sells) {
                    button(self, b, 12.0);
                }
                let mut note = Batch::new(w, h);
                note.text(rx + 30.0, ry + 96.0 + pv.rows.len() as f32 * 40.0, 10.0, &pv.note, 1.0);
                self.flush(gl, &note, [0.6, 0.66, 0.8, 0.95]);
            }
            if let Some(gv) = &fl.groups {
                // the fire groups panel (MechWarrior style): drag a weapon onto a group; click a listed weapon to take it out
                let [rx, ry, rw, rh] = fl.region;
                let mut veil = Batch::new(w, h);
                veil.rect(rx, ry, rw, rh);
                self.flush(gl, &veil, [0.03, 0.04, 0.09, 0.95]);
                let mut head = Batch::new(w, h);
                head.text(rx + 30.0, ry + 22.0, 16.0, "FIRE GROUPS", 1.5);
                head.text(
                    rx + 30.0,
                    ry + 46.0,
                    10.0,
                    "DRAG A WEAPON ONTO A GROUP   CLICK ONE LISTED IN A GROUP TO TAKE IT OUT   A WEAPON CAN BE IN SEVERAL",
                    1.0,
                );
                head.text(
                    rx + 30.0,
                    ry + rh - 150.0,
                    10.0,
                    "IN THE FIGHT: [ ] CHANGE GROUP   BACKSLASH CYCLES SINGLE, CHAIN, FIRE ALL   LEFT CLICK FIRES THE GROUP   MIDDLE CLICK ALPHA STRIKE",
                    1.0,
                );
                self.flush(gl, &head, [1.0, 0.85, 0.3, 0.98]);
                for b in &gv.weapons {
                    button(self, b, 11.0);
                }
                for bx in &gv.boxes {
                    let mut back = Batch::new(w, h);
                    back.rect(bx.rect[0], bx.rect[1], bx.rect[2], bx.rect[3]);
                    self.flush(gl, &back, if bx.hover { [0.16, 0.2, 0.34, 0.95] } else { [0.09, 0.11, 0.2, 0.95] });
                    let mut t = Batch::new(w, h);
                    t.text(bx.rect[0] + 8.0, bx.rect[1] + 8.0, 12.0, &bx.title, 1.0);
                    self.flush(gl, &t, [0.5, 0.8, 1.0, 0.98]);
                    for m in &bx.members {
                        button(self, m, 10.0);
                    }
                }
            }
            if let Some(wv) = &fl.weapons {
                // the weapons screen: pattern, aim and fire groups per weapon, or for a whole group at once
                let [rx, ry, rw, rh] = fl.region;
                let mut veil = Batch::new(w, h);
                veil.rect(rx, ry, rw, rh);
                self.flush(gl, &veil, [0.03, 0.04, 0.09, 0.95]);
                let mut head = Batch::new(w, h);
                head.text(rx + 30.0, ry + 22.0, 16.0, "WEAPONS", 1.5);
                head.text(rx + 30.0, ry + 46.0, 10.0, "CLICK A GROUP TAB TO SET THE WHOLE GROUP   CLICK ANYWHERE ELSE TO CLOSE   Z UNDOES", 1.0);
                self.flush(gl, &head, [1.0, 0.85, 0.3, 0.98]);
                for b in wv.tabs.iter().chain(&wv.group_ctl) {
                    button(self, b, 11.0);
                }
                for r in &wv.rows {
                    let mut t = Batch::new(w, h);
                    t.text(r.pos[0], r.pos[1], 12.0, &r.label, 1.0);
                    self.flush(gl, &t, [0.82, 0.9, 1.0, 0.98]);
                    let mut t = Batch::new(w, h);
                    t.text(r.pos[0], r.pos[1] + 17.0, 9.0, &r.info, 1.0);
                    self.flush(gl, &t, [0.55, 0.62, 0.78, 0.95]);
                    for b in &r.btns {
                        button(self, b, 10.0);
                    }
                }
                let mut note = Batch::new(w, h);
                note.text(rx + 30.0, ry + rh - 24.0, 10.0, &wv.note, 1.0);
                self.flush(gl, &note, [0.6, 0.66, 0.8, 0.95]);
            }
            if let Some(dv) = fl.weapons.as_ref().and_then(|wv| wv.dial.as_ref()) {
                // the aim dial: a disc, a tick for straight ahead, a line for every projectile of the pattern (the central one bright)
                let [px, py, pw, ph] = dv.panel;
                let mut back = Batch::new(w, h);
                back.rect(px, py, pw, ph);
                self.flush(gl, &back, [0.05, 0.07, 0.14, 0.99]);
                let mut head = Batch::new(w, h);
                head.text(px + 14.0, py + 12.0, 13.0, &dv.title, 1.0);
                head.text(px + 14.0, py + 34.0, 9.0, "PRESS AND DRAG ANYWHERE ON THE PANEL: THE CENTRAL SHOT FOLLOWS THE MOUSE", 1.0);
                self.flush(gl, &head, [1.0, 0.85, 0.3, 0.98]);
                let [cx, cy] = dv.center;
                let mut ring = Batch::new(w, h);
                let n = 72;
                for k in 0..n {
                    let (a0, a1) = (k as f32 / n as f32 * std::f32::consts::TAU, (k + 1) as f32 / n as f32 * std::f32::consts::TAU);
                    ring.line(cx + a0.sin() * dv.radius, cy - a0.cos() * dv.radius, cx + a1.sin() * dv.radius, cy - a1.cos() * dv.radius, 2.0);
                }
                for k in 0..24 {
                    // a tick every 15 degrees, longer every 90
                    let a = k as f32 * 15.0f32.to_radians();
                    let r0 = dv.radius - if k % 6 == 0 { 14.0 } else { 6.0 };
                    ring.line(cx + a.sin() * r0, cy - a.cos() * r0, cx + a.sin() * dv.radius, cy - a.cos() * dv.radius, 1.5);
                }
                self.flush(gl, &ring, [0.45, 0.55, 0.78, 0.9]);
                let mut lab = Batch::new(w, h);
                lab.text(cx - 14.0, cy - dv.radius - 22.0, 10.0, "AHEAD", 1.0);
                lab.text(cx + dv.radius + 8.0, cy - 5.0, 9.0, "90", 1.0);
                lab.text(cx - 10.0, cy + dv.radius + 8.0, 9.0, "180", 1.0);
                lab.text(cx - dv.radius - 28.0, cy - 5.0, 9.0, "270", 1.0);
                self.flush(gl, &lab, [0.6, 0.66, 0.8, 0.95]);
                let mut side = Batch::new(w, h);
                for (k, (a, b)) in dv.lines.iter().enumerate() {
                    if k != dv.centre_line {
                        side.line(a[0], a[1], b[0], b[1], 2.0);
                    }
                }
                self.flush(gl, &side, [0.9, 0.55, 0.2, 0.95]);
                if let Some((a, b)) = dv.lines.get(dv.centre_line) {
                    let mut mid = Batch::new(w, h);
                    mid.line(a[0], a[1], b[0], b[1], 4.0);
                    self.flush(gl, &mid, [1.0, 0.9, 0.35, 1.0]);
                }
                let mut t = Batch::new(w, h);
                t.text(px + 14.0, py + ph - 84.0, 12.0, &dv.readout, 1.0);
                self.flush(gl, &t, [0.85, 0.92, 1.0, 0.98]);
                for b in &dv.buttons {
                    button(self, b, 11.0);
                }
            }
            if let Some(name) = &fl.drag {
                let tw = Batch::text_width(name, 12.0);
                let [cx, cy] = f.garage_cross.unwrap_or([0.0, 0.0]);
                let mut back = Batch::new(w, h);
                back.rect(cx + 14.0, cy + 14.0, tw + 20.0, 26.0);
                self.flush(gl, &back, [0.85, 0.62, 0.10, 0.9]);
                let mut t = Batch::new(w, h);
                t.text(cx + 24.0, cy + 20.0, 12.0, name, 1.0);
                self.flush(gl, &t, [0.05, 0.05, 0.08, 1.0]);
            }
            if let (Some(d), false) = (&fl.deploy, fl.codex || fl.parts.is_some() || fl.groups.is_some() || fl.weapons.is_some()) {
                button(self, d, 14.0);
            }
            if let Some(po) = fl.popup.as_ref().filter(|_| !fl.codex && fl.parts.is_none() && fl.groups.is_none() && fl.weapons.is_none()) {
                let [px, py, pw, ph] = po.panel;
                let mut back = Batch::new(w, h);
                back.rect(px, py, pw, ph);
                self.flush(gl, &back, [0.03, 0.04, 0.09, 1.0]);
                for (c, r, label, on) in &po.faces {
                    let mut back = Batch::new(w, h);
                    back.hex(c[0], c[1], *r);
                    self.flush(gl, &back, if *on { [0.85, 0.62, 0.10, 0.97] } else { [0.08, 0.10, 0.18, 0.96] });
                    let mut rim = Batch::new(w, h);
                    rim.hex_outline(c[0], c[1], *r, 2.0);
                    self.flush(gl, &rim, [1.0, 0.85, 0.3, 0.95]);
                    let mut t = Batch::new(w, h);
                    let size = (*r * 0.6).clamp(9.0, 16.0);
                    t.text(c[0] - Batch::text_width(label, size) * 0.5, c[1] - size * 0.5, size, label, 1.0);
                    self.flush(gl, &t, if *on { [0.05, 0.05, 0.08, 1.0] } else { [0.9, 0.93, 1.0, 0.95] });
                }
                // a button in an element's colour: its edge and text (the element button and the picker)
                let tinted = |this: &Self, b: &crate::flat::FlatBtn, size: f32, col: [f32; 3]| {
                    let [x, y, bw, bh] = b.rect;
                    let mut back = Batch::new(w, h);
                    back.rect(x, y, bw, bh);
                    this.flush(
                        gl,
                        &back,
                        if b.on {
                            [col[0] * 0.35, col[1] * 0.35, col[2] * 0.35, 0.97]
                        } else if b.hover {
                            [0.22, 0.28, 0.42, 0.95]
                        } else {
                            [0.10, 0.13, 0.22, 0.95]
                        },
                    );
                    let mut edge = Batch::new(w, h);
                    edge.line(x, y, x + bw, y, 1.5);
                    edge.line(x, y + bh, x + bw, y + bh, 1.5);
                    edge.line(x, y, x, y + bh, 1.5);
                    edge.line(x + bw, y, x + bw, y + bh, 1.5);
                    this.flush(gl, &edge, [col[0], col[1], col[2], if b.on || b.hover { 1.0 } else { 0.8 }]);
                    let mut t = Batch::new(w, h);
                    t.text(x + (bw - Batch::text_width(&b.label, size)) * 0.5, y + (bh - size) * 0.5, size, &b.label, 1.0);
                    this.flush(gl, &t, [col[0].max(0.45), col[1].max(0.45), col[2].max(0.45), 1.0]);
                };
                for (i, b) in po.buttons.iter().enumerate() {
                    match po.element {
                        Some((k, e)) if k == i => tinted(self, b, 11.0, crate::garage::element_rgb(Some(e))),
                        _ => button(self, b, 11.0),
                    }
                }
                for (b, e) in &po.picker {
                    tinted(self, b, 11.0, crate::garage::element_rgb(Some(*e)));
                }
            }
            if let Some((panel, items)) = &fl.drawer {
                let mut back = Batch::new(w, h);
                back.rect(panel[0], panel[1], panel[2], panel[3]);
                self.flush(gl, &back, [0.05, 0.07, 0.11, 0.98]);
                for b in items {
                    button(self, b, 11.0);
                }
            }
        }
        if let Some(p) = &f.garage_panel {
            let (pw, px, py) = (340.0, w - 24.0 - 340.0, 70.0);
            let shown = crate::flat::rows_shown(h);
            let sel = p.rows.iter().position(|r| r.2).unwrap_or(0);
            let first = sel.saturating_sub(shown - 1).min(p.rows.len().saturating_sub(shown));
            let rows: Vec<&(String, u8, bool, Option<u8>)> = p.rows.iter().skip(first).take(shown).collect();
            let last = first + rows.len();
            let bottom = h - 14.0; // nothing is drawn below this: the lines that do not fit are dropped, the key hints first
            let wrap_w = pw - 28.0;
            let summary: Vec<String> = p.summary.iter().flat_map(|l| wrap_line(l, 11.0, wrap_w)).collect();
            let shot_lines: Vec<String> = p.shots.iter().flat_map(|l| wrap_line(l, 11.0, wrap_w)).collect();
            let shots_h = if shot_lines.is_empty() { 0.0 } else { 8.0 + shot_lines.len() as f32 * 17.0 };
            let ph = (18.0
                + 22.0
                + rows.len().max(1) as f32 * 19.0
                + 12.0
                + summary.len() as f32 * 17.0
                + shots_h
                + 12.0
                + p.hints.len() as f32 * 15.0
                + 12.0
                + 22.0)
                .min(bottom - py + 8.0);
            let mut panel = Batch::new(w, h);
            panel.rect(px, py, pw, ph);
            self.flush(gl, &panel, [0.05, 0.07, 0.14, 0.88]);
            let mut y = py + 12.0;
            let mut head = Batch::new(w, h);
            let range = if p.rows.len() > rows.len() { format!("   {}-{} OF {}", first + 1, last, p.rows.len()) } else { String::new() };
            head.text(px + 14.0, y, 14.0, &format!("HAUL {}{}", p.rows.len(), range), 1.0);
            self.flush(gl, &head, with(acc, 0.98));
            y += 26.0;
            if rows.is_empty() {
                let mut b = Batch::new(w, h);
                b.text(px + 14.0, y, 11.0, "EMPTY - KILL SOMETHING OR PRESS F4", 1.0);
                self.flush(gl, &b, [0.7, 0.75, 0.85, 0.8]);
                y += 19.0;
            }
            for (label, rarity, selected, syn) in rows {
                let c = rarity_rgb(*rarity);
                let mut chip = Batch::new(w, h);
                chip.rect(px + 12.0, y - 1.0, 6.0, 15.0);
                self.flush(gl, &chip, [c[0], c[1], c[2], 0.95]);
                if syn.is_some() {
                    // the element's own colour, a second chip at the right of the row
                    let e = crate::garage::element_rgb(*syn);
                    let mut ec = Batch::new(w, h);
                    ec.rect(px + pw - 22.0, y - 1.0, 8.0, 15.0);
                    self.flush(gl, &ec, [e[0], e[1], e[2], 0.95]);
                }
                let mut b = Batch::new(w, h);
                b.text(px + 26.0, y, if *selected { 13.0 } else { 11.0 }, label, 1.0);
                self.flush(gl, &b, if *selected { with(acc, 0.98) } else { [0.82, 0.88, 0.95, 0.88] });
                y += 19.0;
            }
            y += 12.0;
            for line in &summary {
                if y > bottom - 14.0 {
                    break;
                }
                let mut b = Batch::new(w, h);
                b.text(px + 14.0, y, 11.0, line, 1.0);
                self.flush(gl, &b, if line.starts_with('!') { [1.0, 0.45, 0.4, 0.95] } else { [0.85, 0.92, 1.0, 0.92] });
                y += 17.0;
            }
            if !shot_lines.is_empty() {
                y += 8.0;
                for line in &shot_lines {
                    if y > bottom - 14.0 {
                        break;
                    }
                    let mut b = Batch::new(w, h);
                    b.text(px + 14.0, y, 11.0, line, 1.0);
                    self.flush(gl, &b, [1.0, 0.82, 0.45, 0.95]);
                    y += 17.0;
                }
            }
            y += 12.0;
            for line in &p.hints {
                if y > bottom - 12.0 {
                    break;
                }
                let mut b = Batch::new(w, h);
                b.text(px + 14.0, y, 9.0, line, 1.0);
                self.flush(gl, &b, with(sec, 0.6));
                y += 15.0;
            }
            y += 10.0;
            let note = match (&p.message, p.unsaved) {
                (Some(m), _) => Some(m.clone()),
                (None, true) => Some("UNSAVED CHANGES - S SAVES".to_string()),
                _ => None,
            };
            if let Some(m) = note {
                let mut b = Batch::new(w, h);
                b.text(px + 14.0, y, 12.0, &m, 1.0);
                self.flush(gl, &b, with(acc, 0.98));
            }
        }
        if let Some(b) = &f.board {
            // the shop's tournament board: three brackets side by side, the player lit, the player's next opponent marked
            let (bw, bh) = ((w - 80.0).min(1100.0), (h - 80.0).min(620.0));
            let (bx, by) = ((w - bw) * 0.5, (h - bh) * 0.5);
            let mut back = Batch::new(w, h);
            back.rect(bx, by, bw, bh);
            self.flush(gl, &back, [0.03, 0.04, 0.09, 0.96]);
            let mut edge = Batch::new(w, h);
            edge.line(bx, by, bx + bw, by, 2.0);
            edge.line(bx, by + bh, bx + bw, by + bh, 2.0);
            edge.line(bx, by, bx, by + bh, 2.0);
            edge.line(bx + bw, by, bx + bw, by + bh, 2.0);
            self.flush(gl, &edge, with(acc, 0.8));
            let mut head = Batch::new(w, h);
            head.text(bx + 20.0, by + 16.0, 14.0, &b.title, 1.0);
            self.flush(gl, &head, with(acc, 0.98));
            let colw = (bw - 40.0) / 3.0;
            let rows = (((bh - 190.0) / 17.0) as usize).max(4);
            for (ci, (name, list)) in b.columns.iter().enumerate() {
                let x = bx + 20.0 + ci as f32 * colw;
                let mut t = Batch::new(w, h);
                t.text(x, by + 52.0, 12.0, &format!("{} ({})", name, list.len()), 1.0);
                self.flush(gl, &t, [0.5, 0.8, 1.0, 0.98]);
                for (k, (who, mark)) in list.iter().take(rows).enumerate() {
                    let mut l = Batch::new(w, h);
                    l.text(x, by + 74.0 + k as f32 * 17.0, if *mark > 0 { 12.0 } else { 10.0 }, who, 1.0);
                    self.flush(
                        gl,
                        &l,
                        match mark {
                            2 => [1.0, 0.9, 0.35, 1.0],
                            1 => [1.0, 0.5, 0.4, 1.0],
                            _ => [0.82, 0.88, 0.96, 0.9],
                        },
                    );
                }
                if list.len() > rows {
                    let mut m = Batch::new(w, h);
                    m.text(x, by + 74.0 + rows as f32 * 17.0, 10.0, &format!("+{} MORE", list.len() - rows), 1.0);
                    self.flush(gl, &m, with(sec, 0.6));
                }
            }
            let base = by + bh - 100.0;
            let mut res = Batch::new(w, h);
            for (k, line) in b.last.iter().rev().take(3).enumerate() {
                res.text(bx + 20.0, base + k as f32 * 15.0, 10.0, line, 1.0);
            }
            if !b.out.is_empty() {
                res.text(bx + 20.0, base - 22.0, 10.0, &format!("OUT: {}", b.out.iter().take(10).cloned().collect::<Vec<_>>().join(", ")), 1.0);
            }
            self.flush(gl, &res, [0.7, 0.76, 0.88, 0.95]);
            let mut foot = Batch::new(w, h);
            foot.text(bx + bw - 20.0 - Batch::text_width(&b.footer, 13.0), by + bh - 30.0, 13.0, &b.footer, 1.0);
            self.flush(gl, &foot, with(acc, 0.98));
        }
        if let Some(wr) = &f.warroom {
            let (pw, px, py) = ((w - 80.0).min(860.0), ((w - 860.0) * 0.5).max(40.0), 60.0);
            let shown = 14usize;
            let sel = wr.rows.iter().position(|r| r.2).unwrap_or(0);
            let first = sel.saturating_sub(shown - 1).min(wr.rows.len().saturating_sub(shown));
            let rows: Vec<&(String, u8, bool)> = wr.rows.iter().skip(first).take(shown).collect();
            let ph = 24.0 + 30.0 + rows.len().max(1) as f32 * 20.0 + 16.0 + wr.detail.len() as f32 * 17.0 + 16.0 + 18.0 + 28.0;
            let mut back = Batch::new(w, h);
            back.rect(px, py, pw, ph);
            self.flush(gl, &back, [0.04, 0.05, 0.10, 0.94]);
            let mut head = Batch::new(w, h);
            head.text(px + 16.0, py + 14.0, 15.0, "WAR ROOM", 1.5);
            self.flush(gl, &head, with(acc, 0.98));
            let mut tx = px + 160.0;
            for (i, name) in crate::warroom::TABS.iter().enumerate() {
                let label = format!("{} {}", i + 1, name);
                let mut b = Batch::new(w, h);
                b.text(tx, py + 16.0, if i == wr.tab { 13.0 } else { 11.0 }, &label, 1.0);
                self.flush(gl, &b, if i == wr.tab { with(acc, 0.98) } else { with(sec, 0.6) });
                tx += Batch::text_width(&label, 13.0) + 30.0;
            }
            let mut y = py + 54.0;
            for (text, tone, selected) in rows {
                if *selected {
                    let mut hl = Batch::new(w, h);
                    hl.rect(px + 8.0, y - 3.0, pw - 16.0, 19.0);
                    self.flush(gl, &hl, [1.0, 1.0, 1.0, 0.10]);
                }
                let c = match tone {
                    1 => [0.45, 0.95, 0.55, 0.95],
                    2 => [1.0, 0.50, 0.40, 0.95],
                    3 => [0.62, 0.68, 0.78, 0.8],
                    _ => [0.88, 0.93, 1.0, 0.95],
                };
                let mut b = Batch::new(w, h);
                b.text(px + 18.0, y, 12.0, text, 1.0);
                self.flush(gl, &b, c);
                y += 20.0;
            }
            y += 14.0;
            for line in &wr.detail {
                let mut b = Batch::new(w, h);
                b.text(px + 18.0, y, 10.0, line, 1.0);
                self.flush(gl, &b, [0.78, 0.86, 0.96, 0.85]);
                y += 17.0;
            }
            y += 14.0;
            let mut hint = Batch::new(w, h);
            hint.text(px + 18.0, y, 10.0, &wr.hints, 1.0);
            self.flush(gl, &hint, with(sec, 0.65));
            if let Some(m) = &wr.message {
                let mut b = Batch::new(w, h);
                b.text(px + 18.0, y + 22.0, 11.0, m, 1.0);
                self.flush(gl, &b, with(acc, 0.98));
            }
        }
        if let Some((title, detail)) = &f.inspector {
            // the detail may carry several lines (location and rarity, then the tile's settings and what it carried)
            let lines: Vec<&str> = detail.split('\n').collect();
            let (pw, ph) = (440.0, 44.0 + lines.len() as f32 * 17.0);
            let (px, py) = match (&f.flat, f.garage_cross) {
                (Some(fl), Some(c)) => ((c[0] + 22.0).min(fl.region[2] - pw - 8.0).max(8.0), (c[1] + 22.0).min(h - ph - 8.0).max(8.0)),
                _ => (24.0, h - 48.0 - ph),
            };
            let mut panel = Batch::new(w, h);
            panel.rect(px, py, pw, ph);
            self.flush(gl, &panel, [0.05, 0.07, 0.14, 0.85]);
            let mut t = Batch::new(w, h);
            t.text(px + 14.0, py + 12.0, 17.0, title, 1.0);
            self.flush(gl, &t, with(acc, 0.98));
            for (i, line) in lines.iter().enumerate() {
                let mut d = Batch::new(w, h);
                d.text(px + 14.0, py + 40.0 + i as f32 * 17.0, 12.0, line, 1.0);
                self.flush(gl, &d, [0.85, 0.9, 0.97, 0.95]);
            }
        }
        // drawn last, over the tiles and panels, or the hexes would hide it
        if let Some(pos) = f.garage_cross {
            self.draw_garage_cross(gl, w, h, pos);
        }
        if let Some(text) = f.subtitle.as_ref().filter(|_| !f.menu.as_ref().is_some_and(|m| m.splash)) {
            // a line each, stacked upward from the foot (a game mode's status and shop are two)
            for (i, line) in text.lines().rev().enumerate() {
                // smaller if the screen is too narrow for it
                let th = 14.0 * ((w - 40.0) / Batch::text_width(line, 14.0).max(1.0)).min(1.0);
                let (tw, ty) = (Batch::text_width(line, th), h - 132.0 - i as f32 * 28.0);
                let mut back = Batch::new(w, h);
                back.rect(w * 0.5 - tw * 0.5 - 12.0, ty - 6.0, tw + 24.0, th + 12.0);
                self.flush(gl, &back, [0.04, 0.05, 0.10, 0.72]);
                let mut t = Batch::new(w, h);
                t.text(w * 0.5 - tw * 0.5, ty, th, line, 1.0);
                self.flush(gl, &t, [1.0, 0.86, 0.55, 0.98]);
            }
        }
        if f.show_reticle {
            // damage numbers over the bots they hit
            for (at, text, th, col) in &f.numbers {
                let mut b = Batch::new(w, h);
                b.text(at[0] - Batch::text_width(text, *th) * 0.5, at[1] - th * 0.5, *th, text, if *th > 16.0 { 1.6 } else { 1.2 });
                self.flush(gl, &b, *col);
            }
            // hurt: a red edge round the screen for a moment, pulsing slowly when the body is nearly gone, and an arc toward each hit
            let edge = (f.hurt_edge * 0.18).max(f.low_pulse * 0.16);
            if edge > 0.01 {
                for (k, a) in [(0.0f32, 1.0f32), (10.0, 0.5), (20.0, 0.22)] {
                    let mut e = Batch::new(w, h);
                    let t = 10.0;
                    e.rect(k, k, w - 2.0 * k, t);
                    e.rect(k, h - k - t, w - 2.0 * k, t);
                    e.rect(k, k + t, t, h - 2.0 * k - 2.0 * t);
                    e.rect(w - k - t, k + t, t, h - 2.0 * k - 2.0 * t);
                    self.flush(gl, &e, [0.85, 0.08, 0.05, edge * a]);
                }
            }
            for (at, a) in &f.hurt {
                // a short solid arc, thickest in the middle, toward the hit
                let (dx, dy) = (at[0] - w * 0.5, at[1] - h * 0.5);
                let r = dx.hypot(dy);
                for k in -10i32..=10 {
                    let ang = dy.atan2(dx) + k as f32 * 0.012;
                    let s = 9.0 - (k.abs() as f32) * 0.5;
                    let mut b = Batch::new(w, h);
                    b.rect(w * 0.5 + ang.cos() * r - s * 0.5, h * 0.5 + ang.sin() * r - s * 0.5, s, s);
                    self.flush(gl, &b, [1.0, 0.2, 0.1, (a * 0.85 * (1.0 - k.abs() as f32 / 12.0)).clamp(0.0, 1.0)]);
                }
            }
        }
        if let (true, Some((name, hp, chip, card))) = (f.show_reticle, &f.boss) {
            // the boss bar (the report, item 15): wide across the top, notches at two thirds and one third, the last blows as a pale chip
            let (bw, bh) = ((w * 0.5).min(640.0), 12.0);
            let (bx, by) = (w * 0.5 - bw * 0.5, 64.0);
            let mut back = Batch::new(w, h);
            back.rect(bx - 3.0, by - 3.0, bw + 6.0, bh + 6.0);
            self.flush(gl, &back, [0.03, 0.03, 0.06, 0.8]);
            let mut ch = Batch::new(w, h);
            ch.rect(bx, by, bw * chip.clamp(0.0, 1.0), bh);
            self.flush(gl, &ch, [1.0, 0.92, 0.8, 0.85]);
            let mut fill = Batch::new(w, h);
            fill.rect(bx, by, bw * hp.clamp(0.0, 1.0), bh);
            self.flush(gl, &fill, [0.92, 0.22, 0.14, 0.95]);
            let mut notch = Batch::new(w, h);
            for k in [1.0 / 3.0, 2.0 / 3.0] {
                notch.rect(bx + bw * k - 1.5, by - 4.0, 3.0, bh + 8.0);
            }
            self.flush(gl, &notch, [0.03, 0.03, 0.06, 0.9]);
            let mut t = Batch::new(w, h);
            t.text(w * 0.5 - Batch::text_width(name, 11.0) * 0.5, by - 18.0, 11.0, name, 1.2);
            self.flush(gl, &t, [1.0, 0.85, 0.75, 0.95]);
            if *card > 0.01 {
                // the intro card: the name, big, low in the middle of the screen
                let th = (h / 768.0).clamp(0.8, 2.0) * 34.0;
                let mut c = Batch::new(w, h);
                c.text(w * 0.5 - Batch::text_width(name, th) * 0.5, h * 0.30, th, name, 3.0);
                self.flush(gl, &c, [1.0, 0.82, 0.68, *card]);
                let sub = "BIG, CROSS AND ON YOUR TABLE";
                let mut s2 = Batch::new(w, h);
                s2.text(w * 0.5 - Batch::text_width(sub, 12.0) * 0.5, h * 0.30 + th + 12.0, 12.0, sub, 1.2);
                self.flush(gl, &s2, [0.95, 0.6, 0.5, *card * 0.9]);
            }
        }
        if let Some(parts) = &f.down {
            // the death screen (the report, item 20): what hurt you most, so the next try can answer it; a key starts it again
            let pw = 380.0;
            let (px, py) = (w * 0.5 - pw * 0.5, h * 0.30);
            let mut back = Batch::new(w, h);
            back.rect(px, py, pw, 70.0 + parts.len() as f32 * 24.0);
            self.flush(gl, &back, [0.10, 0.02, 0.03, 0.82]);
            let title = "WHAT HURT YOU";
            let mut t = Batch::new(w, h);
            t.text(w * 0.5 - Batch::text_width(title, 15.0) * 0.5, py + 12.0, 15.0, title, 1.5);
            self.flush(gl, &t, [1.0, 0.55, 0.45, 0.95]);
            for (k, (label, share)) in parts.iter().enumerate() {
                let y = py + 42.0 + k as f32 * 24.0;
                let mut bar = Batch::new(w, h);
                bar.rect(px + 130.0, y + 2.0, (pw - 190.0) * share.clamp(0.0, 1.0), 10.0);
                self.flush(gl, &bar, [0.95, 0.35, 0.25, 0.85]);
                let mut l = Batch::new(w, h);
                l.text(px + 16.0, y, 11.0, label, 1.0);
                let pct = format!("{:.0}%", share * 100.0);
                l.text(px + pw - 16.0 - Batch::text_width(&pct, 11.0), y, 11.0, &pct, 1.0);
                self.flush(gl, &l, [1.0, 0.9, 0.85, 0.95]);
            }
        }
        if let (true, Some((title, lines))) = (f.show_reticle, &f.tally) {
            // the end-of-wave tally: a panel in the upper middle, each line counting up in turn
            let pw = 360.0;
            let (px, py) = (w * 0.5 - pw * 0.5, h * 0.22);
            let a = lines.first().map_or(0.0, |l| l.3).max(0.35);
            let mut back = Batch::new(w, h);
            back.rect(px, py, pw, 46.0 + lines.len() as f32 * 26.0);
            self.flush(gl, &back, [0.04, 0.06, 0.12, 0.78 * a]);
            let mut t = Batch::new(w, h);
            t.text(w * 0.5 - Batch::text_width(title, 16.0) * 0.5, py + 12.0, 16.0, title, 1.6);
            self.flush(gl, &t, with(acc, a));
            for (k, (label, value, col, al)) in lines.iter().enumerate() {
                let y = py + 44.0 + k as f32 * 26.0;
                let mut l = Batch::new(w, h);
                l.text(px + 18.0, y, 12.0, label, 1.0);
                self.flush(gl, &l, with(sec, 0.8 * al));
                let mut v = Batch::new(w, h);
                let th = if label == "LOOT" { 11.0 } else { 14.0 };
                v.text(px + pw - 18.0 - Batch::text_width(value, th), y - 1.0, th, value, 1.3);
                self.flush(gl, &v, [col[0], col[1], col[2], *al]);
            }
            // the crate reveal: a row of cards under the panel, each turning over in turn (a flip: it grows from a sliver), the best last;
            // a card lands with a flash of its rarity's colour, a big one for a Legendary or Mythic
            let n = f.reveal.len();
            if n > 0 {
                let (cw, ch, gap) = (150.0f32, 66.0f32, 12.0f32);
                let total = n as f32 * (cw + gap) - gap;
                let x0 = w * 0.5 - total * 0.5;
                let cy = py + 58.0 + lines.len().max(4) as f32 * 26.0;
                for (k, (label, rarity, turn, flash, fade)) in f.reveal.iter().enumerate() {
                    let (turn, flash, fade) = (*turn, *flash, *fade);
                    if turn <= 0.0 {
                        continue; // not dealt yet: its slot stays empty
                    }
                    let col = rarity_rgb(*rarity);
                    let cx = x0 + k as f32 * (cw + gap) + cw * 0.5;
                    let half = cw * 0.5 * (turn * turn * (3.0 - 2.0 * turn)).max(0.04);
                    if flash > 0.0 {
                        let grow = if *rarity >= 3 { 26.0 } else { 10.0 } * flash;
                        let mut burst = Batch::new(w, h);
                        burst.rect(cx - half - grow, cy - grow, 2.0 * (half + grow), ch + 2.0 * grow);
                        self.flush(gl, &burst, [col[0], col[1], col[2], (if *rarity >= 3 { 0.55 } else { 0.35 }) * flash * fade]);
                    }
                    let mut back = Batch::new(w, h);
                    back.rect(cx - half, cy, 2.0 * half, ch);
                    self.flush(gl, &back, [0.04, 0.05, 0.10, 0.92 * fade]);
                    let mut band = Batch::new(w, h);
                    band.rect(cx - half, cy, 2.0 * half, 5.0);
                    band.rect(cx - half, cy + ch - 3.0, 2.0 * half, 3.0);
                    self.flush(gl, &band, [col[0], col[1], col[2], fade]);
                    if turn >= 1.0 {
                        // the name over two lines: the rarity, then what it is
                        let (first, rest) = label.split_once(' ').unwrap_or((label.as_str(), ""));
                        for (i, (line, size)) in [(first, 10.0f32), (rest, 11.0f32)].iter().enumerate() {
                            let size = if Batch::text_width(line, *size) > cw - 14.0 { *size * (cw - 14.0) / Batch::text_width(line, *size) } else { *size };
                            let mut t = Batch::new(w, h);
                            t.text(cx - Batch::text_width(line, size) * 0.5, cy + 17.0 + i as f32 * 20.0, size, line, if i == 1 { 1.2 } else { 1.0 });
                            self.flush(gl, &t, if i == 0 { [col[0], col[1], col[2], fade] } else { [0.95, 0.96, 1.0, fade] });
                        }
                        if flash > 0.0 {
                            let mut white = Batch::new(w, h);
                            white.rect(cx - half, cy, 2.0 * half, ch);
                            self.flush(gl, &white, [1.0, 1.0, 1.0, 0.6 * flash * fade]);
                        }
                    }
                }
            }
        }
        if let (true, Some((slots, note))) = (f.show_reticle, &f.powers) {
            // power-ups held, bottom right: the selected one bigger and marked, each in its own colour, the keys and the block's last wave under them
            let base = h - 70.0;
            let mut b = Batch::new(w, h);
            b.text(w - 24.0 - Batch::text_width(note, 10.0), base, 10.0, note, 1.0);
            self.flush(gl, &b, with(sec, 0.7));
            for (k, (name, col, sel)) in slots.iter().rev().enumerate() {
                let th = if *sel { 14.0 } else { 11.0 };
                let line = if *sel { format!("> {name}") } else { name.clone() };
                let y = base - 22.0 - k as f32 * 20.0;
                let tw = Batch::text_width(&line, th);
                let mut back = Batch::new(w, h);
                back.rect(w - 32.0 - tw, y - 4.0, tw + 16.0, th + 8.0);
                self.flush(gl, &back, [0.05, 0.07, 0.14, if *sel { 0.85 } else { 0.6 }]);
                let mut t = Batch::new(w, h);
                t.text(w - 24.0 - tw, y, th, &line, 1.0);
                self.flush(gl, &t, [col[0], col[1], col[2], if *sel { 1.0 } else { 0.75 }]);
            }
        }
        if f.show_reticle && !f.fire_groups.is_empty() {
            // the weapons list, top right under the haul line: the active group's weapons bright
            for (k, (line, bright)) in f.fire_groups.iter().enumerate() {
                let th = if k == 0 {
                    13.0
                } else if *bright {
                    12.0
                } else {
                    10.0
                };
                let top = if f.minimap.is_some() { 208.0 } else { 46.0 }; // under the minimap
                let mut b = Batch::new(w, h);
                b.text(w - 24.0 - Batch::text_width(line, th), top + k as f32 * 17.0, th, line, 1.0);
                self.flush(gl, &b, if *bright { with(acc, 0.95) } else { with(sec, 0.55) });
            }
        }
        if let (true, Some(sel)) = (f.show_reticle, f.weapon) {
            for k in 0..pixbots_sim::WEAPON_COUNT {
                let label = format!("{} {}", k + 1, pixbots_sim::WeaponKind::from_index(k).name());
                let th = if k == sel { 15.0 } else { 11.0 };
                let mut b = Batch::new(w, h);
                b.text(w - 24.0 - Batch::text_width(&label, th), h - 112.0 + k as f32 * 20.0, th, &label, 1.0);
                self.flush(gl, &b, if k == sel { with(acc, 0.95) } else { with(sec, 0.5) });
            }
        }
        if f.show_reticle {
            if let (Some(a), Some(t)) = (f.aim_px, f.torso_px) {
                // Zoom: the aim ring is wide while the torso is far behind the aim and contracts to a tight ring as they converge.
                let r = 18.0 + (f.lead * 150.0).clamp(0.0, 80.0);
                let mut ring = Batch::new(w, h);
                ring.ring(a[0], a[1], r, 1.0, 40);
                for k in 0..4 {
                    let ang = k as f32 * std::f32::consts::FRAC_PI_2;
                    let (c, s) = (ang.cos(), ang.sin());
                    ring.line(a[0] + c * (r + 3.0), a[1] + s * (r + 3.0), a[0] + c * (r + 11.0), a[1] + s * (r + 11.0), 1.0);
                }
                if f.inset.is_none() {
                    self.flush(gl, &ring, with(acc, 0.85));
                }
                let mut link = Batch::new(w, h);
                let (dx, dy) = (a[0] - t[0], a[1] - t[1]);
                if (dx * dx + dy * dy).sqrt() > r + 6.0 {
                    link.line(t[0], t[1], a[0], a[1], 1.0);
                }
                self.flush(gl, &link, [1.0, 1.0, 1.0, 0.35]);
                let mut torso = Batch::new(w, h);
                torso.line(t[0] - 8.0, t[1], t[0] + 8.0, t[1], 1.0);
                torso.line(t[0], t[1] - 8.0, t[0], t[1] + 8.0, 1.0);
                self.flush(gl, &torso, with(sec, 0.85));
            }
        }
        if let Some(m) = f.menu.as_ref().filter(|m| m.splash) {
            self.draw_splash(gl, w, h, m, acc);
        } else if let Some(m) = &f.menu {
            // UI motion (the report, item 22): the page eases in (ease-out over 250 ms, rising 24 px), the selected row pops from 0.95 in 60 ms
            let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
            let k = ease(m.age / 0.25);
            let mut veil = Batch::new(w, h);
            veil.rect(0.0, 0.0, w, h);
            self.flush(gl, &veil, [0.02, 0.03, 0.07, 0.82 * k.max(0.35)]);
            // one diagonal wipe of light across the screen as the page opens (350 ms)
            if m.age < 0.35 {
                let p = m.age / 0.35;
                let mut wipe = Batch::new(w, h);
                let bands = 24;
                for b in 0..bands {
                    let y0 = h * b as f32 / bands as f32;
                    let x0 = (p * 1.6 - 0.3) * (w + h) - y0 * 0.6;
                    wipe.rect(x0, y0, w * 0.08, h / bands as f32 + 1.0);
                }
                self.flush(gl, &wipe, [1.0, 0.85, 0.45, 0.10 * (1.0 - p)]);
            }
            let (pw, row_h) = (560.0f32.min(w - 40.0), 30.0);
            let (px, mut y) = ((w - pw) * 0.5, (h - (m.rows.len() as f32 * row_h + 130.0)).max(20.0) * 0.5 + (1.0 - k) * 24.0);
            let mut t = Batch::new(w, h);
            t.text(w * 0.5 - Batch::text_width(&m.title, 22.0) * 0.5, y, 22.0, &m.title, 2.0);
            self.flush(gl, &t, with(acc, 0.98 * k));
            y += 52.0;
            for (label, value, sel) in &m.rows {
                let pop = if *sel && m.sel_age < 0.06 { 0.95 + 0.05 * m.sel_age / 0.06 } else { 1.0 };
                let mut back = Batch::new(w, h);
                back.rect(px + pw * (1.0 - pop) * 0.5, y + (row_h - 4.0) * (1.0 - pop) * 0.5, pw * pop, (row_h - 4.0) * pop);
                self.flush(gl, &back, if *sel { [0.85, 0.62, 0.10, 0.95 * k] } else { [0.08, 0.10, 0.18, 0.9 * k] });
                let mut l = Batch::new(w, h);
                l.text(px + 14.0, y + 7.0, 13.0, label, 1.0);
                self.flush(gl, &l, if *sel { [0.05, 0.05, 0.08, 1.0] } else { [0.9, 0.93, 1.0, 0.95] });
                if !value.is_empty() {
                    let mut v = Batch::new(w, h);
                    v.text(px + pw - 14.0 - Batch::text_width(value, 13.0), y + 7.0, 13.0, value, 1.0);
                    self.flush(gl, &v, if *sel { [0.05, 0.05, 0.08, 1.0] } else { with(acc, 0.98) });
                }
                y += row_h;
            }
            y += 14.0;
            if !m.note.is_empty() {
                let max_nw = (pw + 120.0).min(w - 48.0);
                let mut line = String::new();
                for word in m.note.split_whitespace() {
                    let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                    if Batch::text_width(&cand, 11.0) > max_nw && !line.is_empty() {
                        let mut n = Batch::new(w, h);
                        n.text(w * 0.5 - Batch::text_width(&line, 11.0) * 0.5, y, 11.0, &line, 1.0);
                        self.flush(gl, &n, [0.6, 0.9, 0.6, 0.95]);
                        y += 16.0;
                        line = word.to_string();
                    } else {
                        line = cand;
                    }
                }
                if !line.is_empty() {
                    let mut n = Batch::new(w, h);
                    n.text(w * 0.5 - Batch::text_width(&line, 11.0) * 0.5, y, 11.0, &line, 1.0);
                    self.flush(gl, &n, [0.6, 0.9, 0.6, 0.95]);
                    y += 20.0;
                }
            }
            let mut hint = Batch::new(w, h);
            hint.text(w * 0.5 - Batch::text_width(&m.hint, 10.0) * 0.5, y, 10.0, &m.hint, 1.0);
            self.flush(gl, &hint, [0.6, 0.66, 0.8, 0.95]);
        }
        if let Some(bar) = &f.carrier_bar {
            if let Some([x, y, bw, bh]) = bar.drag {
                let mut b = Batch::new(w, h);
                for (a, c) in [([x, y], [x + bw, y]), ([x + bw, y], [x + bw, y + bh]), ([x + bw, y + bh], [x, y + bh]), ([x, y + bh], [x, y])] {
                    b.line(a[0], a[1], c[0], c[1], 1.5);
                }
                self.flush(gl, &b, [0.4, 1.0, 0.5, 0.95]);
            }
            for &[x, y] in &bar.picked {
                let mut b = Batch::new(w, h);
                for k in 0..16 {
                    let at = |k: usize| (x + (k as f32 * std::f32::consts::TAU / 16.0).cos() * 16.0, y + (k as f32 * std::f32::consts::TAU / 16.0).sin() * 9.0);
                    b.line(at(k).0, at(k).1, at(k + 1).0, at(k + 1).1, 1.5);
                }
                self.flush(gl, &b, [0.4, 1.0, 0.5, 0.95]);
            }
            if let Some([x, y]) = bar.mark {
                let mut b = Batch::new(w, h);
                b.line(x - 9.0, y - 9.0, x + 9.0, y + 9.0, 2.5);
                b.line(x - 9.0, y + 9.0, x + 9.0, y - 9.0, 2.5);
                self.flush(gl, &b, [0.4, 1.0, 0.5, 0.95]);
            }
            let top = h - 62.0 - bar.lines.len() as f32 * 16.0;
            let mut back = Batch::new(w, h);
            back.rect(10.0, top - 6.0, w - 20.0, h - top);
            self.flush(gl, &back, [0.03, 0.05, 0.09, 0.90]);
            for (i, line) in bar.lines.iter().enumerate() {
                let mut t = Batch::new(w, h);
                t.text((w - Batch::text_width(line, 11.0)) * 0.5, top + i as f32 * 16.0, 11.0, line, 1.0);
                self.flush(gl, &t, [0.85, 0.93, 1.0, 1.0]);
            }
            for (r, (label, can)) in carrier_bar_rects(w, h, bar.buttons.len()).iter().zip(&bar.buttons) {
                let [x, y, bw, bh] = *r;
                let mut b = Batch::new(w, h);
                b.rect(x, y, bw, bh);
                self.flush(gl, &b, if *can { [0.14, 0.24, 0.40, 1.0] } else { [0.10, 0.11, 0.15, 1.0] });
                let mut t = Batch::new(w, h);
                t.text(x + (bw - Batch::text_width(label, 11.0)) * 0.5, y + 13.0, 11.0, label, 1.0);
                self.flush(gl, &t, if *can { [1.0, 0.92, 0.6, 1.0] } else { [0.55, 0.58, 0.65, 1.0] });
            }
        }
        if let Some(cs) = &f.carrier_setup {
            let mut back = Batch::new(w, h);
            back.rect(0.0, 0.0, w, h);
            self.flush(gl, &back, [0.02, 0.03, 0.07, 0.90]);
            let mut head = Batch::new(w, h);
            let title = "CARRIER LOADOUT GARAGE";
            head.text((w - Batch::text_width(title, 20.0)) * 0.5, 28.0, 20.0, title, 1.6);
            head.text((w - Batch::text_width(&cs.hint, 11.0)) * 0.5, 58.0, 11.0, &cs.hint, 1.0);
            self.flush(gl, &head, with(acc, 0.98));

            let (rects, launch_rect) = carrier_setup_rects(w, h, cs.slots.len());
            let fit_text = |text: &str, max_w: f32, want: f32| -> f32 {
                let tw = Batch::text_width(text, want);
                if tw > max_w && tw > 1.0 {
                    (want * max_w / tw).max(7.0)
                } else {
                    want
                }
            };
            let draw_btn = |rect: [f32; 4], label: &str, active: bool, col: [f32; 3]| {
                let [bx, by, bw, bh] = rect;
                let mut bg = Batch::new(w, h);
                bg.rect(bx, by, bw, bh);
                self.flush(gl, &bg, if active { [col[0] * 0.30, col[1] * 0.30, col[2] * 0.30, 0.95] } else { [0.10, 0.13, 0.22, 0.94] });
                let mut ed = Batch::new(w, h);
                ed.line(bx, by, bx + bw, by, 1.5);
                ed.line(bx, by + bh, bx + bw, by + bh, 1.5);
                ed.line(bx, by, bx, by + bh, 1.5);
                ed.line(bx + bw, by, bx + bw, by + bh, 1.5);
                self.flush(gl, &ed, [col[0], col[1], col[2], 0.85]);
                let sz = fit_text(label, (bw - 12.0).max(12.0), 11.0);
                let mut tb = Batch::new(w, h);
                tb.text(bx + ((bw - Batch::text_width(label, sz)) * 0.5).max(4.0), by + (bh - sz) * 0.5, sz, label, 1.0);
                self.flush(gl, &tb, [0.94, 0.96, 1.0, 0.98]);
            };

            for (slot, r) in cs.slots.iter().zip(&rects) {
                let [cx, cy, cw, ch] = r.card;
                let mut card = Batch::new(w, h);
                card.rect(cx, cy, cw, ch);
                let lit = slot.selected || slot.hovered;
                self.flush(gl, &card, if lit { [0.08, 0.11, 0.20, 0.95] } else { [0.05, 0.07, 0.13, 0.90] });
                let mut rim = Batch::new(w, h);
                rim.line(cx, cy, cx + cw, cy, if lit { 2.0 } else { 1.0 });
                rim.line(cx, cy + ch, cx + cw, cy + ch, if lit { 2.0 } else { 1.0 });
                rim.line(cx, cy, cx, cy + ch, if lit { 2.0 } else { 1.0 });
                rim.line(cx + cw, cy, cx + cw, cy + ch, if lit { 2.0 } else { 1.0 });
                self.flush(gl, &rim, if lit { [slot.color[0], slot.color[1], slot.color[2], 0.95] } else { [0.25, 0.30, 0.45, 0.7] });

                // Slot header
                let mut sh = Batch::new(w, h);
                let tsz = fit_text(&slot.title, cw - 16.0, 12.0);
                sh.text(cx + (cw - Batch::text_width(&slot.title, tsz)) * 0.5, cy + 14.0, tsz, &slot.title, 1.1);
                self.flush(gl, &sh, [0.75, 0.84, 0.98, 0.95]);

                // Largish hexagonal unit picture
                let [hx, hy] = r.hex_center;
                let mut hbg = Batch::new(w, h);
                hbg.hex(hx, hy, r.hex_r);
                self.flush(gl, &hbg, [slot.color[0] * 0.22, slot.color[1] * 0.22, slot.color[2] * 0.22, 0.95]);
                let mut hin = Batch::new(w, h);
                hin.hex(hx, hy, r.hex_r * 0.84);
                self.flush(gl, &hin, [0.04, 0.06, 0.11, 0.92]);
                let mut htag = Batch::new(w, h);
                let tag_sz = fit_text(&slot.unit_tag, r.hex_r * 1.4, 16.0);
                htag.text(hx - Batch::text_width(&slot.unit_tag, tag_sz) * 0.5, hy - tag_sz * 0.5, tag_sz, &slot.unit_tag, 1.4);
                self.flush(gl, &htag, [slot.color[0], slot.color[1], slot.color[2], 0.98]);

                // Stats line under hex
                let mut st = Batch::new(w, h);
                let ssz = fit_text(&slot.stats_line, cw - 16.0, 10.0);
                st.text(cx + (cw - Batch::text_width(&slot.stats_line, ssz)) * 0.5, hy + r.hex_r + 14.0, ssz, &slot.stats_line, 1.0);
                self.flush(gl, &st, [0.70, 0.82, 0.95, 0.90]);

                // Prev / Dropdown / Next buttons + [B] Config Grid button
                draw_btn(r.prev_btn, "<", false, slot.color);
                draw_btn(r.dropdown, &format!("v {}", slot.unit_name), slot.dropdown_open, slot.color);
                draw_btn(r.next_btn, ">", false, slot.color);
                if slot.configurable {
                    draw_btn(r.config, "[B] CONFIG GRID", slot.selected, acc);
                }
            }

            // Launch button
            draw_btn(launch_rect, "LAUNCH CARRIER [ENTER]", true, acc);

            // Open dropdown menu drawn on top of everything
            for (slot, r) in cs.slots.iter().zip(&rects) {
                if !slot.dropdown_open {
                    continue;
                }
                let total = slot.options.len();
                for (oi, opt) in slot.options.iter().enumerate() {
                    let orect = carrier_dropdown_option_rect(r, oi, total);
                    draw_btn(orect, opt, opt == &slot.unit_name, slot.color);
                }
            }
        }
        unsafe {
            gl.disable(glow::BLEND);
            gl.enable(glow::DEPTH_TEST);
            gl.enable(glow::CULL_FACE);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_hud_scales_up_from_720p_and_never_shrinks_below_it() {
        assert_eq!(ui_scale(720.0), 1.0);
        assert_eq!(ui_scale(600.0), 1.0, "small windows keep full size");
        assert!((ui_scale(1080.0) - 1.5).abs() < 1e-6);
        assert!((ui_scale(2160.0) - 3.0).abs() < 1e-6);
        let (w, h, s) = logical_size(1920.0, 1080.0);
        assert!((w - 1280.0).abs() < 1e-3 && (h - 720.0).abs() < 1e-3 && (s - 1.5).abs() < 1e-6, "1080p lays out like 720p");
    }

    #[test]
    fn the_paper_doll_covers_every_region_once_and_colours_by_damage() {
        let mut seen = [0; 6];
        for (i, ..) in DOLL_BOXES {
            seen[i] += 1;
        }
        assert_eq!(seen, [1; 6]);
        assert!(doll_rgb(1.0)[1] > doll_rgb(1.0)[0], "whole is green");
        assert!(doll_rgb(0.2)[0] > doll_rgb(0.2)[1], "nearly gone is red");
        assert_eq!(doll_rgb(0.0), [0.30, 0.30, 0.34], "lost is grey");
    }

    #[test]
    fn text_draws_every_letter_the_prompts_use_and_has_a_width() {
        let mut b = Batch::new(800.0, 600.0);
        b.text(10.0, 10.0, 20.0, "PRESS ENTER TO START WAVE 1 - CORE DESTROYED / RESTART", 1.0);
        assert!(!b.is_empty());
        for c in "ABCDEFGHIJKLMNOPQRSTUVWXYZ".chars() {
            let mut one = Batch::new(800.0, 600.0);
            one.text(0.0, 0.0, 20.0, &c.to_string(), 1.0);
            assert!(!one.is_empty(), "letter {c} has strokes");
        }
        // dialogue needs lower case (small caps) and punctuation
        for c in "abcdefghijklmnopqrstuvwxyz,!?'\"();_*=<>".chars() {
            let mut one = Batch::new(800.0, 600.0);
            one.text(0.0, 0.0, 20.0, &c.to_string(), 1.0);
            assert!(!one.is_empty(), "glyph {c:?} has strokes");
        }
        assert_eq!(Batch::text_width("hello", 20.0), Batch::text_width("HELLO", 20.0), "small caps keep the advance");
        assert!(Batch::text_width("WAVE", 20.0) > Batch::text_width("W", 20.0));
        assert_eq!(Batch::text_width("", 20.0), 0.0);
    }

    #[test]
    fn other_scripts_draw_from_the_bitmap_font_and_wide_ones_take_two_cells() {
        for c in "ЖжΩωあア中한אﺏกőłč".chars() {
            let mut one = Batch::new(800.0, 600.0);
            one.text(0.0, 0.0, 20.0, &c.to_string(), 1.0);
            assert!(!one.is_empty(), "{c:?} is drawn");
        }
        assert_eq!(Batch::text_width("Ж", 20.0), Batch::text_width("W", 20.0), "one cell");
        assert_eq!(Batch::text_width("中中", 20.0), Batch::text_width("WWWW", 20.0), "two cells each");
        let lines = wrap_line("中中中中中中", 20.0, 100.0);
        assert!(lines.len() > 1 && lines.concat() == "中中中中中中", "{lines:?}");
    }

    #[test]
    fn digits_and_signed_numbers_produce_geometry() {
        let mut b = Batch::new(800.0, 600.0);
        let w = b.number(10.0, 10.0, 14.0, -42, 1.0);
        assert!(w > 20.0 && !b.is_empty());
        let mut one = Batch::new(800.0, 600.0);
        one.digit(0.0, 0.0, 14.0, 1, 1.0);
        let mut eight = Batch::new(800.0, 600.0);
        eight.digit(0.0, 0.0, 14.0, 8, 1.0);
        assert!(eight.verts.len() > one.verts.len(), "8 lights all seven segments, 1 only two");
    }

    #[test]
    fn theme_cycles_parses_and_differs() {
        assert_eq!(HudTheme::Amber.next(), HudTheme::Green);
        assert_eq!(HudTheme::Green.next(), HudTheme::Amber);
        assert_eq!(HudTheme::parse("Green"), Some(HudTheme::Green));
        assert_eq!(HudTheme::parse("amber"), Some(HudTheme::Amber));
        assert_eq!(HudTheme::parse("blue"), None);
        assert_ne!(HudTheme::Amber.accent(), HudTheme::Green.accent());
        assert!(HudTheme::Green.accent()[1] > HudTheme::Green.accent()[0], "green accent is green");
    }
}
