//! The title screen, the menus and the cutscene box.

use super::*;

/// The height of a menu row, and what each further line of a long label adds to it.
const ROW_H: f32 = 30.0;
const ROW_LINE: f32 = 17.0;

/// A row of a menu page: where it is, and its label in as many lines as it takes to stay clear of the value on the right.
pub(super) struct MenuRow {
    pub rect: [f32; 4],
    pub lines: Vec<String>,
}

/// The rows of a menu page, in the middle of the screen with the title over them. Drawing and clicking both go by this.
pub(super) fn menu_rows(w: f32, h: f32, m: &crate::menu::MenuView) -> Vec<MenuRow> {
    let pw = 560.0f32.min(w - 40.0);
    let mut rows: Vec<MenuRow> = m
        .rows
        .iter()
        .map(|(label, value, _)| {
            let taken = if value.is_empty() { 0.0 } else { Batch::text_width(value, 13.0) + 20.0 };
            let lines = wrap_line(&pixbots_build::lang::tr(label), 13.0, (pw - 28.0 - taken).max(pw * 0.4));
            MenuRow { rect: [(w - pw) * 0.5, 0.0, pw, ROW_H + ROW_LINE * lines.len().saturating_sub(1) as f32], lines }
        })
        .collect();
    let tall: f32 = rows.iter().map(|r| r.rect[3]).sum();
    let mut y = (h - (tall + 130.0)).max(20.0) * 0.5 + 52.0;
    for r in &mut rows {
        r.rect[1] = y;
        y += r.rect[3];
    }
    rows
}

/// The title screen, or a menu page over the game.
pub(super) fn menu(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let acc = f.theme.accent();
    if let Some(m) = f.menu.as_ref().filter(|m| m.splash) {
        splash(out, m, acc);
    } else if let Some(m) = &f.menu {
        // UI motion (the report, item 22): the page eases in (ease-out over 250 ms, rising 24 px), the selected row pops from 0.95 in 60 ms
        let ease = |t: f32| 1.0 - (1.0 - t.clamp(0.0, 1.0)).powi(3);
        let k = ease(m.age / 0.25);
        let mut veil = out.batch();
        veil.rect(0.0, 0.0, w, h);
        out.fill(veil, [0.02, 0.03, 0.07, 0.82 * k.max(0.35)]);
        // one diagonal wipe of light across the screen as the page opens (350 ms)
        if m.age < 0.35 {
            let p = m.age / 0.35;
            let mut wipe = out.batch();
            let bands = 24;
            for b in 0..bands {
                let y0 = h * b as f32 / bands as f32;
                let x0 = (p * 1.6 - 0.3) * (w + h) - y0 * 0.6;
                wipe.rect(x0, y0, w * 0.08, h / bands as f32 + 1.0);
            }
            out.fill(wipe, [1.0, 0.85, 0.45, 0.10 * (1.0 - p)]);
        }
        let pw = 560.0f32.min(w - 40.0);
        let (rows, rise) = (menu_rows(w, h, m), (1.0 - k) * 24.0);
        let mut y = rows.first().map_or((h - 130.0).max(20.0) * 0.5, |r| r.rect[1] - 52.0) + rise;
        let mut t = out.batch();
        t.text(w * 0.5 - Batch::text_width(&m.title, 22.0) * 0.5, y, 22.0, &m.title, 2.0);
        out.fill(t, with(acc, 0.98 * k));
        y += 52.0;
        for ((_, value, sel), row) in m.rows.iter().zip(&rows) {
            let [px, _, pw, row_h] = row.rect;
            let pop = if *sel && m.sel_age < 0.06 { 0.95 + 0.05 * m.sel_age / 0.06 } else { 1.0 };
            let mut back = out.batch();
            back.rect(px + pw * (1.0 - pop) * 0.5, y + (row_h - 4.0) * (1.0 - pop) * 0.5, pw * pop, (row_h - 4.0) * pop);
            out.fill(back, if *sel { [0.85, 0.62, 0.10, 0.95 * k] } else { [0.08, 0.10, 0.18, 0.9 * k] });
            let mut l = out.batch();
            for (i, line) in row.lines.iter().enumerate() {
                l.text(px + 14.0, y + 7.0 + i as f32 * ROW_LINE, 13.0, line, 1.0);
            }
            out.fill(l, if *sel { [0.05, 0.05, 0.08, 1.0] } else { [0.9, 0.93, 1.0, 0.95] });
            if !value.is_empty() {
                let mut v = out.batch();
                v.text(px + pw - 14.0 - Batch::text_width(value, 13.0), y + (row_h - 4.0 - 13.0) * 0.5 + 0.5, 13.0, value, 1.0);
                out.fill(v, if *sel { [0.05, 0.05, 0.08, 1.0] } else { with(acc, 0.98) });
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
                    let mut n = out.batch();
                    n.text(w * 0.5 - Batch::text_width(&line, 11.0) * 0.5, y, 11.0, &line, 1.0);
                    out.fill(n, [0.6, 0.9, 0.6, 0.95]);
                    y += 16.0;
                    line = word.to_string();
                } else {
                    line = cand;
                }
            }
            if !line.is_empty() {
                let mut n = out.batch();
                n.text(w * 0.5 - Batch::text_width(&line, 11.0) * 0.5, y, 11.0, &line, 1.0);
                out.fill(n, [0.6, 0.9, 0.6, 0.95]);
                y += 20.0;
            }
        }
        let mut hint = out.batch();
        hint.text(w * 0.5 - Batch::text_width(&m.hint, 10.0) * 0.5, y, 10.0, &m.hint, 1.0);
        out.fill(hint, [0.6, 0.66, 0.8, 0.95]);
    }
}

/// The title screen: the scene stays clear on the right, where the camera orbits the bot; a soft dark gradient on the left carries the logo, the
/// tagline and the menu. Eases in like every page.
pub(super) fn splash(out: &mut Canvas, m: &crate::menu::MenuView, acc: [f32; 3]) {
    let (w, h) = (out.w, out.h);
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
        let mut b = out.batch();
        b.rect(x0, 0.0, x1 - x0, h);
        out.fill(b, [0.02, 0.03, 0.07, a * k]);
    }
    // a thin bar along the bottom for the hint, like a film's letterbox
    let mut bar = out.batch();
    bar.rect(0.0, h - 34.0, w, 34.0);
    out.fill(bar, [0.0, 0.0, 0.0, 0.55 * k]);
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
        let mut t = out.batch();
        t.text(x + dx, y0 + dy, logo_h, &m.title, thick);
        out.fill(t, col);
    }
    let tag = "A TOY-TABLE WAR IN THE BACK OF A GAME SHOP";
    let mut tl = out.batch();
    tl.text(x + 4.0, y0 + logo_h * 1.25, (logo_h * 0.2).clamp(11.0, 16.0), tag, 1.0);
    out.fill(tl, [0.85, 0.88, 0.95, 0.9 * k]);
    // the menu: plain rows, the selected one marked by an amber bar and a nudge to the right
    let (row_h, size) = (34.0, 15.0);
    let mut y = y0 + logo_h * 1.25 + 56.0;
    for (i, (label, _, sel)) in m.rows.iter().enumerate() {
        let appear = ease((m.age - 0.15 - i as f32 * 0.06) / 0.3);
        let nudge = if *sel { 14.0 * if m.sel_age < 0.12 { m.sel_age / 0.12 } else { 1.0 } } else { 0.0 };
        if *sel {
            let mut b = out.batch();
            b.rect(x, y + 4.0, 5.0, row_h - 10.0);
            out.fill(b, with(acc, appear));
        }
        let mut l = out.batch();
        l.text(x + 16.0 + nudge - (1.0 - appear) * 20.0, y + 9.0, size, label, if *sel { 1.6 } else { 1.0 });
        out.fill(l, if *sel { with(acc, appear) } else { [0.82, 0.86, 0.95, 0.85 * appear] });
        y += row_h;
    }
    // the note for the selected row (the tagline already says what the game is)
    if !m.note.is_empty() && m.note != tag {
        let mut n = out.batch();
        n.text(x + 16.0, y + 12.0, 11.0, &m.note, 1.0);
        out.fill(n, [0.6, 0.9, 0.6, 0.95 * k]);
    }
    let mut hint = out.batch();
    hint.text(x, h - 22.0, 10.0, &m.hint, 1.0);
    out.fill(hint, [0.6, 0.66, 0.8, 0.9 * k]);
}

/// The cutscene overlay: letterbox bars, the dialogue box with its typewriter text, and a skip hint.
pub(super) fn cutscene(out: &mut Canvas, line: Option<(&str, &str, usize, bool)>, t: f32) {
    let (w, h) = (out.w, out.h);
    let mut bars = out.batch();
    bars.rect(0.0, 0.0, w, h * 0.115);
    bars.rect(0.0, h * 0.885, w, h * 0.115);
    out.fill(bars, [0.0, 0.0, 0.0, 1.0]);
    let mut hint = out.batch();
    hint.text(w - 24.0 - Batch::text_width("esc  skip", 11.0), 12.0, 11.0, "esc  skip", 1.0);
    out.fill(hint, [0.7, 0.75, 0.85, 0.55]);
    if let Some((name, text, shown, complete)) = line {
        // the whole line is laid out before the first letter shows, so no word jumps to the next row as it is typed; a long one makes the box taller
        let (px, pw, foot) = (w * 0.10, w * 0.80, h * 0.855);
        let th = (h * 0.026).clamp(15.0, 21.0);
        let whole = pixbots_build::lang::tr(text);
        let rows = wrap_line(&whole, th, pw - 36.0);
        let ph = (h * 0.155).max(40.0 + rows.len() as f32 * th * 1.35 + 10.0);
        let py = foot - ph;
        let mut panel = out.batch();
        panel.rect(px, py, pw, ph);
        out.fill(panel, [0.05, 0.07, 0.14, 0.90]);
        let mut edge = out.batch();
        edge.line(px, py, px + pw, py, 1.0);
        edge.line(px, py + ph, px + pw, py + ph, 1.0);
        edge.line(px, py, px, py + ph, 1.0);
        edge.line(px + pw, py, px + pw, py + ph, 1.0);
        out.fill(edge, [0.32, 0.42, 0.62, 0.95]);
        let mut nm = out.batch();
        nm.text(px + 18.0, py + 12.0, 15.0, name, 1.0);
        out.fill(nm, [0.70, 0.95, 1.0, 1.0]);
        // the letters typed so far (spaces are not counted: wrapping drops some); a translation types at the pace of the original
        let letters = |s: &str| s.chars().filter(|c| !c.is_whitespace()).count();
        let typed: String = text.chars().take(shown).collect();
        let mut left = if complete { usize::MAX } else { letters(&typed) * letters(&whole) / letters(text).max(1) };
        let mut tb = out.batch();
        for (i, row) in rows.iter().enumerate() {
            let part: String = row
                .chars()
                .take_while(|c| {
                    let on = c.is_whitespace() || left > 0;
                    left = left.saturating_sub(usize::from(!c.is_whitespace()));
                    on
                })
                .collect();
            tb.text(px + 18.0, py + 40.0 + i as f32 * (th * 1.35), th, &part, 1.0);
        }
        out.fill(tb, [0.93, 0.95, 0.99, 1.0]);
        if complete && (t * 2.0) as i32 % 2 == 0 {
            let mut go = out.batch();
            go.text(px + pw - 40.0, py + ph - 26.0, 14.0, ">", 1.5);
            out.fill(go, [0.70, 0.95, 1.0, 0.95]);
        }
    }
}
