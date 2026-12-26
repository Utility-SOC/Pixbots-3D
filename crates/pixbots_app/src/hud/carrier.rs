//! The carrier's command bar and its setup screen.

use super::*;

/// The command bar, the selection box and the marks of a carrier fight.
pub(super) fn carrier_bar(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let Some(bar) = &f.carrier_bar else { return };
    if let Some([x, y, bw, bh]) = bar.drag {
        let mut b = out.batch();
        for (a, c) in [([x, y], [x + bw, y]), ([x + bw, y], [x + bw, y + bh]), ([x + bw, y + bh], [x, y + bh]), ([x, y + bh], [x, y])] {
            b.line(a[0], a[1], c[0], c[1], 1.5);
        }
        out.fill(b, [0.4, 1.0, 0.5, 0.95]);
    }
    for &[x, y] in &bar.picked {
        let mut b = out.batch();
        for k in 0..16 {
            let at = |k: usize| (x + (k as f32 * std::f32::consts::TAU / 16.0).cos() * 16.0, y + (k as f32 * std::f32::consts::TAU / 16.0).sin() * 9.0);
            b.line(at(k).0, at(k).1, at(k + 1).0, at(k + 1).1, 1.5);
        }
        out.fill(b, [0.4, 1.0, 0.5, 0.95]);
    }
    if let Some([x, y]) = bar.mark {
        let mut b = out.batch();
        b.line(x - 9.0, y - 9.0, x + 9.0, y + 9.0, 2.5);
        b.line(x - 9.0, y + 9.0, x + 9.0, y - 9.0, 2.5);
        out.fill(b, [0.4, 1.0, 0.5, 0.95]);
    }
    let top = h - 62.0 - bar.lines.len() as f32 * 16.0;
    let mut back = out.batch();
    back.rect(10.0, top - 6.0, w - 20.0, h - top);
    out.fill(back, [0.03, 0.05, 0.09, 0.90]);
    for (i, line) in bar.lines.iter().enumerate() {
        let mut t = out.batch();
        t.text((w - Batch::text_width(line, 11.0)) * 0.5, top + i as f32 * 16.0, 11.0, line, 1.0);
        out.fill(t, [0.85, 0.93, 1.0, 1.0]);
    }
    for (r, (label, can)) in carrier_bar_rects(w, h, bar.buttons.len()).iter().zip(&bar.buttons) {
        let [x, y, bw, bh] = *r;
        let mut b = out.batch();
        b.rect(x, y, bw, bh);
        out.fill(b, if *can { [0.14, 0.24, 0.40, 1.0] } else { [0.10, 0.11, 0.15, 1.0] });
        let mut t = out.batch();
        t.text(x + (bw - Batch::text_width(label, 11.0)) * 0.5, y + 13.0, 11.0, label, 1.0);
        out.fill(t, if *can { [1.0, 0.92, 0.6, 1.0] } else { [0.55, 0.58, 0.65, 1.0] });
    }
}

/// The carrier's five slots before the launch.
pub(super) fn carrier_setup(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let acc = f.theme.accent();
    let Some(cs) = &f.carrier_setup else { return };
    let mut back = out.batch();
    back.rect(0.0, 0.0, w, h);
    out.fill(back, [0.02, 0.03, 0.07, 0.90]);
    let mut head = out.batch();
    let title = "CARRIER LOADOUT GARAGE";
    head.text((w - Batch::text_width(title, 20.0)) * 0.5, 28.0, 20.0, title, 1.6);
    head.text((w - Batch::text_width(&cs.hint, 11.0)) * 0.5, 58.0, 11.0, &cs.hint, 1.0);
    out.fill(head, with(acc, 0.98));

    let (rects, launch_rect) = carrier_setup_rects(w, h, cs.slots.len());
    let fit_text = |text: &str, max_w: f32, want: f32| -> f32 {
        let tw = Batch::text_width(text, want);
        if tw > max_w && tw > 1.0 {
            (want * max_w / tw).max(7.0)
        } else {
            want
        }
    };
    let draw_btn = |out: &mut Canvas, rect: [f32; 4], label: &str, active: bool, col: [f32; 3]| {
        let [bx, by, bw, bh] = rect;
        let mut bg = out.batch();
        bg.rect(bx, by, bw, bh);
        out.fill(bg, if active { [col[0] * 0.30, col[1] * 0.30, col[2] * 0.30, 0.95] } else { [0.10, 0.13, 0.22, 0.94] });
        let mut ed = out.batch();
        ed.line(bx, by, bx + bw, by, 1.5);
        ed.line(bx, by + bh, bx + bw, by + bh, 1.5);
        ed.line(bx, by, bx, by + bh, 1.5);
        ed.line(bx + bw, by, bx + bw, by + bh, 1.5);
        out.fill(ed, [col[0], col[1], col[2], 0.85]);
        let sz = fit_text(label, (bw - 12.0).max(12.0), 11.0);
        let mut tb = out.batch();
        tb.text(bx + ((bw - Batch::text_width(label, sz)) * 0.5).max(4.0), by + (bh - sz) * 0.5, sz, label, 1.0);
        out.fill(tb, [0.94, 0.96, 1.0, 0.98]);
    };

    for (slot, r) in cs.slots.iter().zip(&rects) {
        let [cx, cy, cw, ch] = r.card;
        let mut card = out.batch();
        card.rect(cx, cy, cw, ch);
        let lit = slot.selected || slot.hovered;
        out.fill(card, if lit { [0.08, 0.11, 0.20, 0.95] } else { [0.05, 0.07, 0.13, 0.90] });
        let mut rim = out.batch();
        rim.line(cx, cy, cx + cw, cy, if lit { 2.0 } else { 1.0 });
        rim.line(cx, cy + ch, cx + cw, cy + ch, if lit { 2.0 } else { 1.0 });
        rim.line(cx, cy, cx, cy + ch, if lit { 2.0 } else { 1.0 });
        rim.line(cx + cw, cy, cx + cw, cy + ch, if lit { 2.0 } else { 1.0 });
        out.fill(rim, if lit { [slot.color[0], slot.color[1], slot.color[2], 0.95] } else { [0.25, 0.30, 0.45, 0.7] });

        // Slot header
        let mut sh = out.batch();
        let tsz = fit_text(&slot.title, cw - 16.0, 12.0);
        sh.text(cx + (cw - Batch::text_width(&slot.title, tsz)) * 0.5, cy + 14.0, tsz, &slot.title, 1.1);
        out.fill(sh, [0.75, 0.84, 0.98, 0.95]);

        // Largish hexagonal unit picture
        let [hx, hy] = r.hex_center;
        let mut hbg = out.batch();
        hbg.hex(hx, hy, r.hex_r);
        out.fill(hbg, [slot.color[0] * 0.22, slot.color[1] * 0.22, slot.color[2] * 0.22, 0.95]);
        let mut hin = out.batch();
        hin.hex(hx, hy, r.hex_r * 0.84);
        out.fill(hin, [0.04, 0.06, 0.11, 0.92]);
        let mut htag = out.batch();
        let tag_sz = fit_text(&slot.unit_tag, r.hex_r * 1.4, 16.0);
        htag.text(hx - Batch::text_width(&slot.unit_tag, tag_sz) * 0.5, hy - tag_sz * 0.5, tag_sz, &slot.unit_tag, 1.4);
        out.fill(htag, [slot.color[0], slot.color[1], slot.color[2], 0.98]);

        // Stats line under hex
        let mut st = out.batch();
        let ssz = fit_text(&slot.stats_line, cw - 16.0, 10.0);
        st.text(cx + (cw - Batch::text_width(&slot.stats_line, ssz)) * 0.5, hy + r.hex_r + 14.0, ssz, &slot.stats_line, 1.0);
        out.fill(st, [0.70, 0.82, 0.95, 0.90]);

        // Prev / Dropdown / Next buttons + [B] Config Grid button
        draw_btn(out, r.prev_btn, "<", false, slot.color);
        draw_btn(out, r.dropdown, &format!("v {}", slot.unit_name), slot.dropdown_open, slot.color);
        draw_btn(out, r.next_btn, ">", false, slot.color);
        if slot.configurable {
            draw_btn(out, r.config, "[B] CONFIG GRID", slot.selected, acc);
        }
    }

    // Launch button
    draw_btn(out, launch_rect, "LAUNCH CARRIER [ENTER]", true, acc);

    // Open dropdown menu drawn on top of everything
    for (slot, r) in cs.slots.iter().zip(&rects) {
        if !slot.dropdown_open {
            continue;
        }
        let total = slot.options.len();
        for (oi, opt) in slot.options.iter().enumerate() {
            let orect = carrier_dropdown_option_rect(r, oi, total);
            draw_btn(out, orect, opt, opt == &slot.unit_name, slot.color);
        }
    }
}
