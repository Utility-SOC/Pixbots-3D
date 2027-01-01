//! Words on the screen: banners, toasts, notes, the lesson panel and subtitles.

use super::*;

/// Centre-screen message: a dark backing strip, the title big and the prompt below it, with a hint line at the bottom.
pub(super) fn banner(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
    let Some((title, prompt)) = &f.banner else { return };
    let (th, ph) = (34.0, 20.0);
    let (tw, pw) = (Batch::text_width(title, th), Batch::text_width(prompt, ph));
    let bw = tw.max(pw) + 80.0;
    let (bx, by) = (w * 0.5 - bw * 0.5, h * 0.74);
    let mut back = out.batch();
    back.rect(bx, by - 18.0, bw, th + ph + 52.0);
    out.fill(back, [0.06, 0.07, 0.09, 0.62]);
    let mut t = out.batch();
    t.text(w * 0.5 - tw * 0.5, by, th, title, 2.0);
    out.fill(t, with(acc, 0.95));
    let mut p = out.batch();
    p.text(w * 0.5 - pw * 0.5, by + th + 22.0, ph, prompt, 1.5);
    out.fill(p, with(sec, 0.95));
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
        let mut hb = out.batch();
        hb.text(w * 0.5 - hw * 0.5, h - 44.0 + i as f32 * 18.0, 11.0, hint, 1.0);
        out.fill(hb, with(acc, 0.7));
    }
}

/// A sticky note from Frank.
pub(super) fn franks_note(out: &mut Canvas, f: &HudFrame) {
    let w = out.w;
    let Some((text, alpha)) = &f.note else { return };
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
    let mut paper = out.batch();
    paper.rect(px, py, pw, ph);
    out.fill(paper, [0.98, 0.92, 0.52, 0.96 * alpha]);
    let mut tape = out.batch();
    tape.rect(px + pw * 0.5 - 24.0, py - 6.0, 48.0, 12.0);
    out.fill(tape, [0.85, 0.85, 0.80, 0.8 * alpha]);
    let mut who = out.batch();
    who.text(px + 14.0, py + 12.0, 12.0, "FRANK", 1.0);
    out.fill(who, [0.55, 0.30, 0.10, *alpha]);
    let mut ink = out.batch();
    for (i, l) in lines.iter().enumerate() {
        ink.text(px + 14.0, py + 32.0 + i as f32 * th * 1.4, th, l, 1.0);
    }
    out.fill(ink, [0.16, 0.12, 0.06, *alpha]);
}

/// What the haul holds, in one line.
pub(super) fn haul_line(out: &mut Canvas, f: &HudFrame) {
    let w = out.w;
    let sec = f.theme.secondary();
    let splash = f.menu.as_ref().is_some_and(|m| m.splash);
    let Some((tiles, parts)) = f.loot.haul.filter(|_| !splash) else { return };
    let label = format!("HAUL  {tiles} TILES  {parts} PARTS");
    let mut b = out.batch();
    b.text(w - 24.0 - Batch::text_width(&label, 12.0), 22.0, 12.0, &label, 1.0);
    out.fill(b, with(sec, 0.75));
}

/// Pickups and news, fading out.
pub(super) fn toasts(out: &mut Canvas, f: &HudFrame) {
    let w = out.w;
    for (i, (text, rarity, age)) in f.loot.toasts.iter().enumerate() {
        let fade = (1.0 - (age - 3.0).max(0.0) / 1.5).clamp(0.0, 1.0);
        let slide = (1.0 - (age / 0.18).min(1.0)) * 24.0;
        let list_h = if f.show_reticle && !f.fire_groups.is_empty() { f.fire_groups.len() as f32 * 17.0 + 12.0 } else { 0.0 };
        let top = if f.minimap.is_some() { 208.0 } else { 46.0 };
        let (th, y) = (13.0, top + list_h + i as f32 * 20.0);
        let x = w - 24.0 - Batch::text_width(text, th) + slide;
        let mut chip = out.batch();
        chip.rect(x - 14.0, y - 3.0, 8.0, th + 6.0);
        out.fill(chip, {
            let c = rarity_rgb(*rarity);
            [c[0], c[1], c[2], 0.95 * fade]
        });
        let mut b = out.batch();
        b.text(x, y, th, text, 1.0);
        out.fill(b, [0.95, 0.96, 0.98, 0.95 * fade]);
    }
}

/// The Training lesson: a panel on the left under the health bar, the teacher's words, the goal and its bar
/// on the table: left, under the health bar; in the garage: the free space under the haul panel on the right
pub(super) fn lesson(out: &mut Canvas, f: &HudFrame) {
    let w = out.w;
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
    let splash = f.menu.as_ref().is_some_and(|m| m.splash);
    let Some(ls) = f.loot.lesson.as_ref().filter(|_| !splash) else { return };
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
    let mut back = out.batch();
    back.rect(px, py, pw, ph);
    out.fill(back, [0.05, 0.07, 0.14, 0.88]);
    let mut head = out.batch();
    head.text(px + 14.0, py + 10.0, 14.0, &format!("{}: {}", ls.teacher, ls.title), 1.1);
    out.fill(head, with(acc, 0.98));
    for (i, r) in rows.iter().enumerate() {
        let mut b = out.batch();
        b.text(px + 14.0, py + 34.0 + i as f32 * th * 1.5, th, &r.to_uppercase(), 1.0);
        out.fill(b, [0.92, 0.94, 0.98, 0.95]);
    }
    let gy = py + 40.0 + rows.len() as f32 * th * 1.5 + 4.0;
    let mut goal = out.batch();
    goal.text(px + 14.0, gy, 12.0, &ls.goal, 1.0);
    out.fill(goal, if ls.done.is_some() { [0.40, 1.0, 0.50, 0.98] } else { with(sec, 0.95) });
    let mut bar = out.batch();
    bar.rect(px + 14.0, gy + 20.0, pw - 28.0, 6.0);
    out.fill(bar, [0.20, 0.24, 0.34, 0.9]);
    let mut fill = out.batch();
    fill.rect(px + 14.0, gy + 20.0, (pw - 28.0) * ls.progress.clamp(0.0, 1.0), 6.0);
    out.fill(fill, [0.40, 1.0, 0.50, 0.95]);
    if let Some(d) = &ls.done {
        let mut b = out.batch();
        b.text(px + 14.0, gy + 34.0, 12.0, d, 1.0);
        out.fill(b, with(acc, 0.98));
    }
}

/// The draft: three cards across the middle, each with its rarity's colour bar and what the tile does, and the way past them underneath
pub(super) fn draft_cards(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let acc = f.theme.accent();
    if f.loot.draft.is_empty() || f.menu.as_ref().is_some_and(|m| m.splash) {
        return;
    }
    let rects = crate::draft::card_rects(w, h, f.loot.draft.len());
    let head = f.loot.draft_head.as_str();
    let (hw, y0) = (Batch::text_width(head, 16.0), rects[0][1]);
    let mut back = out.batch();
    back.rect((w - hw) * 0.5 - 14.0, y0 - 38.0, hw + 28.0, 30.0);
    out.fill(back, [0.05, 0.07, 0.14, 0.90]);
    let mut title = out.batch();
    title.text((w - hw) * 0.5, y0 - 31.0, 16.0, head, 1.2);
    out.fill(title, with(acc, 0.98));
    for (i, (card, [x, y, cw, ch])) in f.loot.draft.iter().zip(rects).enumerate() {
        let over = f.loot.draft_hover == Some(i);
        let mut b = out.batch();
        b.rect(x, y, cw, ch);
        out.fill(b, if over { [0.13, 0.18, 0.30, 0.97] } else { [0.05, 0.07, 0.14, 0.94] });
        if i == 3 {
            let line = format!("{}  {}", card.key, card.kind);
            let mut b = out.batch();
            b.text(x + (cw - Batch::text_width(&line, 12.0)) * 0.5, y + 9.0, 12.0, &line, 1.0);
            out.fill(b, [0.80, 0.86, 0.94, 0.95]);
            continue;
        }
        let c = rarity_rgb(card.rarity);
        let mut bar = out.batch();
        bar.rect(x, y, cw, 6.0);
        out.fill(bar, [c[0], c[1], c[2], 0.95]);
        // the key big, the rarity and the tile beside it, and what it does under them
        let mut k = out.batch();
        k.text(x + 14.0, y + 18.0, 24.0, &card.key, 1.4);
        k.text(x + 52.0, y + 18.0, 11.0, &card.rarity_name, 1.0);
        out.fill(k, [c[0], c[1], c[2], 0.98]);
        let max_w = (cw - 64.0).max(20.0);
        let kw = Batch::text_width(&card.kind, 14.0);
        let size = if kw > max_w && kw > 1.0 { (14.0 * max_w / kw).clamp(8.0, 14.0) } else { 14.0 };
        let mut t = out.batch();
        t.text(x + 52.0, y + 38.0, size, &card.kind, 1.0);
        for (n, line) in wrap_line(&card.text, 10.5, cw - 28.0).iter().take(((ch - 66.0) / 16.0) as usize).enumerate() {
            t.text(x + 14.0, y + 64.0 + n as f32 * 16.0, 10.5, line, 1.0);
        }
        out.fill(t, [0.95, 0.96, 0.98, 0.98]);
    }
}

/// The debug grant panel.
pub(super) fn debug_grants(out: &mut Canvas, f: &HudFrame) {
    let acc = f.theme.accent();
    if !f.loot.debug.is_empty() {
        let (px, py, pw) = (24.0, 70.0, 390.0);
        let ph = 16.0 + f.loot.debug.len() as f32 * 18.0;
        let mut panel = out.batch();
        panel.rect(px, py, pw, ph);
        out.fill(panel, [0.05, 0.07, 0.14, 0.88]);
        for (i, (line, sel)) in f.loot.debug.iter().enumerate() {
            let mut b = out.batch();
            b.text(px + 12.0, py + 10.0 + i as f32 * 18.0, if *sel { 13.0 } else { 11.0 }, line, 1.0);
            out.fill(b, if *sel { with(acc, 0.98) } else { [0.80, 0.86, 0.94, 0.85] });
        }
    }
}

/// A line each, stacked upward from the foot (a game mode's status and shop are two)
pub(super) fn subtitle(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let Some(text) = f.subtitle.as_ref().filter(|_| !f.menu.as_ref().is_some_and(|m| m.splash)) else { return };
    for (i, line) in text.lines().rev().enumerate() {
        // smaller if the screen is too narrow for it
        let th = 14.0 * ((w - 40.0) / Batch::text_width(line, 14.0).max(1.0)).min(1.0);
        let (tw, ty) = (Batch::text_width(line, th), h - 132.0 - i as f32 * 28.0);
        let mut back = out.batch();
        back.rect(w * 0.5 - tw * 0.5 - 12.0, ty - 6.0, tw + 24.0, th + 12.0);
        out.fill(back, [0.04, 0.05, 0.10, 0.72]);
        let mut t = out.batch();
        t.text(w * 0.5 - tw * 0.5, ty, th, line, 1.0);
        out.fill(t, [1.0, 0.86, 0.55, 0.98]);
    }
}

/// A panel of text lines at the top left (the DIY builder's readout): the first line large, the rest smaller, an empty line skipped.
pub(super) fn text_panel(out: &mut Canvas, lines: &[String]) {
    let rows: Vec<&String> = lines.iter().filter(|l| !l.is_empty()).collect();
    // as wide as its longest line
    let wide = rows.iter().enumerate().map(|(i, l)| crate::hud::Batch::text_width(l, if i == 0 { 15.0 } else { 11.0 })).fold(0.0, f32::max);
    let (px, py, pw) = (20.0f32, 20.0f32, (wide + 28.0).max(620.0));
    let ph = 18.0 + rows.len() as f32 * 20.0;
    let mut panel = out.batch();
    panel.rect(px, py, pw, ph);
    out.fill(panel, [0.05, 0.07, 0.14, 0.85]);
    for (i, l) in rows.iter().enumerate() {
        let mut b = out.batch();
        b.text(px + 14.0, py + 10.0 + i as f32 * 20.0, if i == 0 { 15.0 } else { 11.0 }, l, 1.0);
        out.fill(
            b,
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
