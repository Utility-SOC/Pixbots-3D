//! The garage: the flat screen with its panels, the editor panel and the crosshair.

use super::*;
use crate::flat::Flat;

/// A button of the flat garage: lit when it is on or under the cursor, its label shrunk to fit.
pub(super) fn button(out: &mut Canvas, acc: [f32; 3], b: &crate::flat::FlatBtn, size: f32) {
    let [x, y, bw, bh] = b.rect;
    let mut back = out.batch();
    back.rect(x, y, bw, bh);
    out.fill(
        back,
        if b.on {
            with(acc, 0.30)
        } else if b.hover {
            [0.22, 0.28, 0.42, 0.95]
        } else {
            [0.10, 0.13, 0.22, 0.92]
        },
    );
    let mut edge = out.batch();
    edge.line(x, y, x + bw, y, 1.5);
    edge.line(x, y + bh, x + bw, y + bh, 1.5);
    edge.line(x, y, x, y + bh, 1.5);
    edge.line(x + bw, y, x + bw, y + bh, 1.5);
    out.fill(edge, if b.on || b.hover { with(acc, 0.9) } else { [0.35, 0.42, 0.58, 0.8] });
    let mut t = out.batch();
    let max_w = (bw - 10.0).max(10.0);
    let tw = Batch::text_width(&b.label, size);
    let fit = if tw > max_w && tw > 1.0 { (size * max_w / tw).max(7.0) } else { size };
    let fw = Batch::text_width(&b.label, fit);
    t.text(x + ((bw - fw) * 0.5).max(4.0), y + (bh - fit) * 0.5, fit, &b.label, 1.0);
    out.fill(t, if b.on || b.hover { with(acc, 0.98) } else { [0.82, 0.88, 0.96, 0.92] });
}

/// The part's hex grid: each tile's face, rim and label.
fn grid(out: &mut Canvas, fl: &Flat) {
    for hx in &fl.hexes {
        let (cx, cy) = (hx.c[0], hx.c[1]);
        let mut fill = out.batch();
        fill.hex(cx, cy, hx.r);
        // half see-through (the user's garage spec, P4.7): the bot turns slowly behind the grid
        out.fill(fill, [hx.fill[0], hx.fill[1], hx.fill[2], if hx.empty { 0.28 } else { 0.42 }]);
        let mut rim = out.batch();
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
        out.fill(rim, if hx.hover { [1.0, 1.0, 1.0, 1.0] } else { [hx.rim[0], hx.rim[1], hx.rim[2], 0.95] });
        if hx.broken {
            let mut ring = out.batch();
            ring.hex_outline(cx, cy, hx.r * 1.08, 5.0);
            out.fill(ring, [1.0, 0.22, 0.18, 1.0]);
        }
        for &d in &hx.ticks {
            let a = (60.0 * d as f32).to_radians();
            let mut tick = out.batch();
            tick.line(cx + a.cos() * hx.r * 0.45, cy + a.sin() * hx.r * 0.45, cx + a.cos() * hx.r * 0.9, cy + a.sin() * hx.r * 0.9, 3.0);
            out.fill(tick, [1.0, 0.95, 0.6, 0.95]);
        }
        if hx.picked {
            let mut pk = out.batch();
            pk.hex_outline(cx, cy, hx.r + 3.0, 3.0);
            out.fill(pk, [0.35, 1.0, 0.45, 1.0]);
        }
        if let Some(icon) = hx.glyph.as_deref().and_then(tile_icon) {
            let k = hx.r * 0.55;
            let mut ic = out.batch();
            for line in icon {
                for seg in line.windows(2) {
                    ic.line(cx + seg[0].0 * k, cy + seg[0].1 * k, cx + seg[1].0 * k, cy + seg[1].1 * k, (hx.r * 0.08).max(2.0));
                }
            }
            out.fill(ic, [1.0, 0.78, 0.15, 0.98]);
        } else if let Some(name) = hx.glyph.as_deref() {
            let label = crate::flat::short_name(name);
            let size = (hx.r * 0.34).clamp(8.0, 15.0);
            let tw = Batch::text_width(&label, size);
            let size = if tw > hx.r * 1.5 { size * hx.r * 1.5 / tw } else { size };
            let mut t = out.batch();
            t.text(cx - Batch::text_width(&label, size) * 0.5, cy - size * 0.5, size, &label, 1.0);
            out.fill(t, [1.0, 0.78, 0.15, 0.98]);
        }
        if !hx.label.is_empty() {
            let size = (hx.r * 0.34).clamp(8.0, 15.0);
            let tw = Batch::text_width(&hx.label, size);
            let size = if tw > hx.r * 1.5 { size * hx.r * 1.5 / tw } else { size };
            let mut t = out.batch();
            t.text(cx - Batch::text_width(&hx.label, size) * 0.5, cy - size * 0.5, size, &hx.label, 1.0);
            out.fill(t, if hx.empty { [0.45, 0.85, 0.95, 0.9] } else { [0.05, 0.06, 0.10, 0.98] });
        }
    }
}

/// Static path arrows: yellow, with a head, over the tiles
fn path_arrows(out: &mut Canvas, fl: &Flat) {
    if !fl.arrows.is_empty() {
        let mut ar = out.batch();
        for (a, b) in &fl.arrows {
            ar.line(a[0], a[1], b[0], b[1], 2.5);
            let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
            let len = (dx * dx + dy * dy).sqrt().max(1e-3);
            let (ux, uy) = (dx / len, dy / len);
            for sgn in [-1.0f32, 1.0] {
                ar.line(b[0], b[1], b[0] - ux * 9.0 + -uy * sgn * 5.0, b[1] - uy * 9.0 + ux * sgn * 5.0, 2.5);
            }
        }
        out.fill(ar, [1.0, 0.80, 0.12, 0.85]);
    }
}

/// The coach: the plain reason the bot is weak, or what to try next.
fn coach(out: &mut Canvas, fl: &Flat) {
    if !fl.coach.is_empty() {
        // the coach: the plain reason the bot is weak, or what to try next, above the action bar (red when something is broken)
        let [cx, cy, cw, ch] = fl.coach_rect;
        let alarm = fl.coach[0].contains("NO ENERGY") || fl.coach[0].contains("NO GUN");
        let mut box_ = out.batch();
        box_.rect(cx, cy, cw, ch);
        out.fill(box_, if alarm { [0.30, 0.07, 0.07, 0.86] } else { [0.05, 0.16, 0.12, 0.86] });
        let mut tag = out.batch();
        tag.text(cx + 10.0, cy + 6.0, 10.0, if alarm { "FIX THIS FIRST" } else { "NEXT STEP" }, 1.0);
        out.fill(tag, if alarm { [1.0, 0.55, 0.5, 1.0] } else { [0.5, 1.0, 0.7, 1.0] });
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
                let mut tb = out.batch();
                tb.text(cx + 10.0, y, 10.0, &r, 1.0);
                out.fill(tb, [0.92, 0.96, 1.0, 0.96]);
                y += 12.0;
            }
        }
    }
}

/// The Field Manual, or the Synergy Codex after its last page.
fn field_manual(out: &mut Canvas, f: &HudFrame, fl: &Flat) {
    let acc = f.theme.accent();
    if fl.codex && fl.manual_page < crate::manual::count() {
        // the Field Manual: how the grid works and builds to copy, one page at a time
        let page = &crate::manual::PAGES[fl.manual_page];
        let [rx, ry, rw, rh] = fl.region;
        let mut veil = out.batch();
        veil.rect(rx, ry, rw, rh);
        out.fill(veil, [0.03, 0.04, 0.09, 0.95]);
        let mut head = out.batch();
        head.text(rx + 30.0, ry + 22.0, 16.0, &format!("FIELD MANUAL: {}", page.title), 1.5);
        head.text(rx + 30.0, ry + 46.0, 10.0, &format!("PAGE {} OF {}   CLICK FOR THE NEXT PAGE", fl.manual_page + 1, crate::manual::count() + 1), 1.0);
        out.fill(head, [1.0, 0.85, 0.3, 0.98]);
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
            let mut tb = out.batch();
            tb.text(rx + 30.0, y, 12.0, &l, 1.0);
            out.fill(tb, [0.75, 0.85, 1.0, 1.0]);
            y += 16.0;
        }
        y += 10.0;
        for item in page.lines {
            let mut dot = out.batch();
            dot.rect(rx + 30.0, y + 3.0, 5.0, 5.0);
            out.fill(dot, [1.0, 0.85, 0.3, 1.0]);
            for l in wrap(item, 11.0) {
                let mut tb = out.batch();
                tb.text(rx + 46.0, y, 11.0, &l, 1.0);
                out.fill(tb, [0.88, 0.92, 1.0, 0.95]);
                y += 14.0;
            }
            y += 8.0;
        }
        if let Some(b) = &fl.manual_copy {
            button(out, acc, b, 13.0);
            let mut note = out.batch();
            note.text(b.rect[0] + b.rect[2] + 16.0, b.rect[1] + 12.0, 10.0, "REPLACES ARMS AND TORSO. OLD TILES GO TO THE HAUL. Z UNDOES.", 1.0);
            out.fill(note, [0.6, 0.66, 0.8, 0.95]);
        }
    } else if fl.codex {
        // the Synergy Codex: every element, its colour, and what it does in this game today
        let [rx, ry, rw, rh] = fl.region;
        let mut veil = out.batch();
        veil.rect(rx, ry, rw, rh);
        out.fill(veil, [0.03, 0.04, 0.09, 0.93]);
        let mut head = out.batch();
        head.text(rx + 30.0, ry + 22.0, 16.0, "SYNERGY CODEX", 1.5);
        head.text(rx + 30.0, ry + 46.0, 10.0, "CLICK ANYWHERE TO CLOSE", 1.0);
        out.fill(head, [1.0, 0.85, 0.3, 0.98]);
        let (tx, width) = (rx + 170.0, rw - 170.0 - 30.0);
        let mut y = ry + 78.0;
        for (i, name, text) in crate::codex::ENTRIES {
            let col = crate::garage::element_rgb(Some(i as u8));
            let mut sw = out.batch();
            sw.rect(rx + 30.0, y, 6.0, 28.0);
            out.fill(sw, [col[0], col[1], col[2], 1.0]);
            let mut nm = out.batch();
            nm.text(rx + 46.0, y + 2.0, 13.0, name, 1.0);
            out.fill(nm, [col[0].max(0.5), col[1].max(0.5), col[2].max(0.5), 1.0]);
            // greedy word wrap into the column
            let (mut line, mut n) = (String::new(), 0);
            for word in text.split_whitespace() {
                let cand = if line.is_empty() { word.to_string() } else { format!("{line} {word}") };
                if Batch::text_width(&cand, 11.0) > width && !line.is_empty() {
                    let mut tb = out.batch();
                    tb.text(tx, y + 2.0 + n as f32 * 14.0, 11.0, &line, 1.0);
                    out.fill(tb, [0.88, 0.92, 1.0, 0.95]);
                    line = word.to_string();
                    n += 1;
                } else {
                    line = cand;
                }
            }
            let mut tb = out.batch();
            tb.text(tx, y + 2.0 + n as f32 * 14.0, 11.0, &line, 1.0);
            out.fill(tb, [0.88, 0.92, 1.0, 0.95]);
            y += (n as f32 + 1.0) * 14.0 + 12.0;
        }
        y += 4.0;
        for note in crate::codex::NOTES {
            let mut nb = out.batch();
            nb.text(rx + 30.0, y, 10.0, note, 1.0);
            out.fill(nb, [0.6, 0.66, 0.8, 0.95]);
            y += 16.0;
        }
    }
}

/// The parts browser: every saved or stock part that fits this slot; a click fits it
fn parts_browser(out: &mut Canvas, f: &HudFrame, fl: &Flat) {
    let acc = f.theme.accent();
    let Some(pv) = &fl.parts else { return };
    let [rx, ry, rw, rh] = fl.region;
    let mut veil = out.batch();
    veil.rect(rx, ry, rw, rh);
    out.fill(veil, [0.03, 0.04, 0.09, 0.95]);
    let mut head = out.batch();
    head.text(rx + 30.0, ry + 22.0, 16.0, &pv.title, 1.5);
    head.text(rx + 30.0, ry + 48.0, 10.0, "CLICK A PART TO FIT IT. BUYING TAKES TWO CLICKS, AND THE PART IS YOURS IN EVERY RUN. CLICK ELSEWHERE TO CLOSE", 1.0);
    out.fill(head, [1.0, 0.85, 0.3, 0.98]);
    for b in pv.rows.iter().chain(&pv.sells) {
        button(out, acc, b, 12.0);
    }
    let mut note = out.batch();
    note.text(rx + 30.0, ry + 96.0 + pv.rows.len() as f32 * 40.0, 10.0, &pv.note, 1.0);
    out.fill(note, [0.6, 0.66, 0.8, 0.95]);
}

/// The fire groups panel (MechWarrior style): drag a weapon onto a group; click a listed weapon to take it out
fn fire_group_panel(out: &mut Canvas, f: &HudFrame, fl: &Flat) {
    let acc = f.theme.accent();
    let Some(gv) = &fl.groups else { return };
    let [rx, ry, rw, rh] = fl.region;
    let mut veil = out.batch();
    veil.rect(rx, ry, rw, rh);
    out.fill(veil, [0.03, 0.04, 0.09, 0.95]);
    let mut head = out.batch();
    head.text(rx + 30.0, ry + 22.0, 16.0, "FIRE GROUPS", 1.5);
    head.text(rx + 30.0, ry + 46.0, 10.0, "DRAG A WEAPON ONTO A GROUP   CLICK ONE LISTED IN A GROUP TO TAKE IT OUT   A WEAPON CAN BE IN SEVERAL", 1.0);
    head.text(
        rx + 30.0,
        ry + rh - 150.0,
        10.0,
        "IN THE FIGHT: [ ] CHANGE GROUP   BACKSLASH CYCLES SINGLE, CHAIN, FIRE ALL   LEFT CLICK FIRES THE GROUP   MIDDLE CLICK ALPHA STRIKE",
        1.0,
    );
    out.fill(head, [1.0, 0.85, 0.3, 0.98]);
    for b in &gv.weapons {
        button(out, acc, b, 11.0);
    }
    for bx in &gv.boxes {
        let mut back = out.batch();
        back.rect(bx.rect[0], bx.rect[1], bx.rect[2], bx.rect[3]);
        out.fill(back, if bx.hover { [0.16, 0.2, 0.34, 0.95] } else { [0.09, 0.11, 0.2, 0.95] });
        let mut t = out.batch();
        t.text(bx.rect[0] + 8.0, bx.rect[1] + 8.0, 12.0, &bx.title, 1.0);
        out.fill(t, [0.5, 0.8, 1.0, 0.98]);
        for m in &bx.members {
            button(out, acc, m, 10.0);
        }
    }
}

/// The weapons screen: pattern, aim and fire groups per weapon, or for a whole group at once
fn weapons_screen(out: &mut Canvas, f: &HudFrame, fl: &Flat) {
    let acc = f.theme.accent();
    let Some(wv) = &fl.weapons else { return };
    let [rx, ry, rw, rh] = fl.region;
    let mut veil = out.batch();
    veil.rect(rx, ry, rw, rh);
    out.fill(veil, [0.03, 0.04, 0.09, 0.95]);
    let mut head = out.batch();
    head.text(rx + 30.0, ry + 22.0, 16.0, "WEAPONS", 1.5);
    head.text(rx + 30.0, ry + 46.0, 10.0, "CLICK A GROUP TAB TO SET THE WHOLE GROUP   CLICK ANYWHERE ELSE TO CLOSE   Z UNDOES", 1.0);
    out.fill(head, [1.0, 0.85, 0.3, 0.98]);
    for b in wv.tabs.iter().chain(&wv.group_ctl) {
        button(out, acc, b, 11.0);
    }
    for r in &wv.rows {
        let mut t = out.batch();
        t.text(r.pos[0], r.pos[1], 12.0, &r.label, 1.0);
        out.fill(t, [0.82, 0.9, 1.0, 0.98]);
        let mut t = out.batch();
        t.text(r.pos[0], r.pos[1] + 17.0, 9.0, &r.info, 1.0);
        out.fill(t, [0.55, 0.62, 0.78, 0.95]);
        for b in &r.btns {
            button(out, acc, b, 10.0);
        }
    }
    let mut note = out.batch();
    note.text(rx + 30.0, ry + rh - 24.0, 10.0, &wv.note, 1.0);
    out.fill(note, [0.6, 0.66, 0.8, 0.95]);
}

/// The aim dial: a disc, a tick for straight ahead, a line for every projectile of the pattern (the central one bright)
fn aim_dial(out: &mut Canvas, f: &HudFrame, fl: &Flat) {
    let acc = f.theme.accent();
    let Some(dv) = fl.weapons.as_ref().and_then(|wv| wv.dial.as_ref()) else { return };
    let [px, py, pw, ph] = dv.panel;
    let mut back = out.batch();
    back.rect(px, py, pw, ph);
    out.fill(back, [0.05, 0.07, 0.14, 0.99]);
    let mut head = out.batch();
    head.text(px + 14.0, py + 12.0, 13.0, &dv.title, 1.0);
    head.text(px + 14.0, py + 34.0, 9.0, "PRESS AND DRAG ANYWHERE ON THE PANEL: THE CENTRAL SHOT FOLLOWS THE MOUSE", 1.0);
    out.fill(head, [1.0, 0.85, 0.3, 0.98]);
    let [cx, cy] = dv.center;
    let mut ring = out.batch();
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
    out.fill(ring, [0.45, 0.55, 0.78, 0.9]);
    let mut lab = out.batch();
    lab.text(cx - 14.0, cy - dv.radius - 22.0, 10.0, "AHEAD", 1.0);
    lab.text(cx + dv.radius + 8.0, cy - 5.0, 9.0, "90", 1.0);
    lab.text(cx - 10.0, cy + dv.radius + 8.0, 9.0, "180", 1.0);
    lab.text(cx - dv.radius - 28.0, cy - 5.0, 9.0, "270", 1.0);
    out.fill(lab, [0.6, 0.66, 0.8, 0.95]);
    let mut side = out.batch();
    for (k, (a, b)) in dv.lines.iter().enumerate() {
        if k != dv.centre_line {
            side.line(a[0], a[1], b[0], b[1], 2.0);
        }
    }
    out.fill(side, [0.9, 0.55, 0.2, 0.95]);
    if let Some((a, b)) = dv.lines.get(dv.centre_line) {
        let mut mid = out.batch();
        mid.line(a[0], a[1], b[0], b[1], 4.0);
        out.fill(mid, [1.0, 0.9, 0.35, 1.0]);
    }
    let mut t = out.batch();
    t.text(px + 14.0, py + ph - 84.0, 12.0, &dv.readout, 1.0);
    out.fill(t, [0.85, 0.92, 1.0, 0.98]);
    for b in &dv.buttons {
        button(out, acc, b, 11.0);
    }
}

/// The name of what is being dragged, beside the cursor.
fn dragged_tile(out: &mut Canvas, f: &HudFrame, fl: &Flat) {
    let Some(name) = &fl.drag else { return };
    let tw = Batch::text_width(name, 12.0);
    let [cx, cy] = f.garage_cross.unwrap_or([0.0, 0.0]);
    let mut back = out.batch();
    back.rect(cx + 14.0, cy + 14.0, tw + 20.0, 26.0);
    out.fill(back, [0.85, 0.62, 0.10, 0.9]);
    let mut t = out.batch();
    t.text(cx + 24.0, cy + 20.0, 12.0, name, 1.0);
    out.fill(t, [0.05, 0.05, 0.08, 1.0]);
}

/// A tile's settings: its faces, buttons and element picker.
fn tile_popup(out: &mut Canvas, f: &HudFrame, fl: &Flat) {
    let acc = f.theme.accent();
    let Some(po) = fl.popup.as_ref().filter(|_| !fl.codex && fl.parts.is_none() && fl.groups.is_none() && fl.weapons.is_none()) else { return };
    let [px, py, pw, ph] = po.panel;
    let mut back = out.batch();
    back.rect(px, py, pw, ph);
    out.fill(back, [0.03, 0.04, 0.09, 1.0]);
    let size = crate::flat::POPUP_TITLE;
    let mut head = out.batch();
    head.text(px + (pw - Batch::text_width(&po.title, size)) * 0.5, py + 8.0, size, &po.title, 1.0);
    out.fill(head, with(acc, 0.95));
    for (c, r, label, on) in &po.faces {
        let mut back = out.batch();
        back.hex(c[0], c[1], *r);
        out.fill(back, if *on { [0.85, 0.62, 0.10, 0.97] } else { [0.08, 0.10, 0.18, 0.96] });
        let mut rim = out.batch();
        rim.hex_outline(c[0], c[1], *r, 2.0);
        out.fill(rim, [1.0, 0.85, 0.3, 0.95]);
        let mut t = out.batch();
        let size = (*r * 0.6).clamp(9.0, 16.0);
        t.text(c[0] - Batch::text_width(label, size) * 0.5, c[1] - size * 0.5, size, label, 1.0);
        out.fill(t, if *on { [0.05, 0.05, 0.08, 1.0] } else { [0.9, 0.93, 1.0, 0.95] });
    }
    // a button in an element's colour: its edge and text (the element button and the picker)
    let tinted = |out: &mut Canvas, b: &crate::flat::FlatBtn, size: f32, col: [f32; 3]| {
        let [x, y, bw, bh] = b.rect;
        let mut back = out.batch();
        back.rect(x, y, bw, bh);
        out.fill(
            back,
            if b.on {
                [col[0] * 0.35, col[1] * 0.35, col[2] * 0.35, 0.97]
            } else if b.hover {
                [0.22, 0.28, 0.42, 0.95]
            } else {
                [0.10, 0.13, 0.22, 0.95]
            },
        );
        let mut edge = out.batch();
        edge.line(x, y, x + bw, y, 1.5);
        edge.line(x, y + bh, x + bw, y + bh, 1.5);
        edge.line(x, y, x, y + bh, 1.5);
        edge.line(x + bw, y, x + bw, y + bh, 1.5);
        out.fill(edge, [col[0], col[1], col[2], if b.on || b.hover { 1.0 } else { 0.8 }]);
        let mut t = out.batch();
        t.text(x + (bw - Batch::text_width(&b.label, size)) * 0.5, y + (bh - size) * 0.5, size, &b.label, 1.0);
        out.fill(t, [col[0].max(0.45), col[1].max(0.45), col[2].max(0.45), 1.0]);
    };
    for (i, b) in po.buttons.iter().enumerate() {
        match po.element {
            Some((k, e)) if k == i => tinted(out, b, 11.0, crate::garage::element_rgb(Some(e))),
            _ => button(out, acc, b, 11.0),
        }
    }
    for (b, e) in &po.picker {
        tinted(out, b, 11.0, crate::garage::element_rgb(Some(*e)));
    }
}

/// The open drop-up of the action bar.
fn drawer(out: &mut Canvas, f: &HudFrame, fl: &Flat) {
    let acc = f.theme.accent();
    let Some((panel, items)) = &fl.drawer else { return };
    let mut back = out.batch();
    back.rect(panel[0], panel[1], panel[2], panel[3]);
    out.fill(back, [0.05, 0.07, 0.11, 0.98]);
    for b in items {
        button(out, acc, b, 11.0);
    }
}

/// The flat garage: a dim veil over the 3D bot, then the tabs, the grid, the action bar
pub(super) fn flat(out: &mut Canvas, f: &HudFrame) {
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
    let Some(fl) = &f.flat else { return };
    let mut veil = out.batch();
    veil.rect(fl.region[0], fl.region[1], fl.region[2], fl.region[3]);
    out.fill(veil, [0.03, 0.04, 0.08, 0.50]); // a 50% panel (the user's spec, P4.7)
    for t in &fl.tabs {
        button(out, acc, t, 12.0);
    }
    let mut title = out.batch();
    title.text(18.0, 56.0, 13.0, &fl.title, 1.0);
    out.fill(title, with(sec, 0.85));
    grid(out, fl);
    path_arrows(out, fl);
    for b in &fl.buttons {
        button(out, acc, b, 11.0);
    }
    for b in &fl.controls {
        button(out, acc, b, 11.0);
    }
    coach(out, fl);
    field_manual(out, f, fl);
    parts_browser(out, f, fl);
    fire_group_panel(out, f, fl);
    weapons_screen(out, f, fl);
    aim_dial(out, f, fl);
    dragged_tile(out, f, fl);
    if let (Some(d), false) = (&fl.deploy, fl.codex || fl.parts.is_some() || fl.groups.is_some() || fl.weapons.is_some()) {
        button(out, acc, d, 14.0);
    }
    tile_popup(out, f, fl);
    drawer(out, f, fl);
}

/// The letter height of the garage's messages.
const NOTE: f32 = 12.0;
/// The height of a line of the bot's stats.
const STAT: f32 = 15.0;

/// The garage editor's panel: the haul, the energy summary and the keys.
pub(super) fn editor_panel(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
    let Some(p) = &f.garage_panel else { return };
    let (pw, px, py) = (340.0, w - 24.0 - 340.0, 70.0);
    let shown = crate::flat::rows_shown(h);
    let sel = p.rows.iter().position(|r| r.2).unwrap_or(0);
    let first = sel.saturating_sub(shown - 1).min(p.rows.len().saturating_sub(shown));
    let rows: Vec<&(String, u8, bool, Option<u8>)> = p.rows.iter().skip(first).take(shown).collect();
    let last = first + rows.len();
    let wrap_w = pw - 28.0;
    // what the garage just said comes before everything else here: its lines are wrapped and their room is kept free at the foot of the column
    let note = match (&p.message, p.unsaved) {
        (Some(m), _) => wrap_line(m, NOTE, wrap_w),
        (None, true) => vec!["UNSAVED CHANGES - S SAVES".to_string()],
        _ => Vec::new(),
    };
    let note_h = if note.is_empty() { 0.0 } else { 10.0 + note.len() as f32 * (NOTE + 5.0) };
    let floor = h - 14.0;
    let bottom = floor - note_h; // the rest stops here: the lines that do not fit are dropped, the key hints first
    let summary: Vec<String> = p.summary.iter().flat_map(|l| wrap_line(l, 11.0, wrap_w)).collect();
    let shot_lines: Vec<String> = p.shots.iter().flat_map(|l| wrap_line(l, 11.0, wrap_w)).collect();
    let shots_h = if shot_lines.is_empty() { 0.0 } else { 8.0 + shot_lines.len() as f32 * 17.0 };
    // a stat the last edit changed has a line to itself, with what it was; the others stand two by two
    let (changed, same): (Vec<_>, Vec<_>) = p.stats.iter().partition(|s| s.1.is_some());
    let stats_h = if p.stats.is_empty() { 0.0 } else { 8.0 + (changed.len() + same.len().div_ceil(2)) as f32 * STAT };
    let ph = (18.0
        + 22.0
        + stats_h
        + rows.len().max(1) as f32 * 19.0
        + 12.0
        + summary.len() as f32 * 17.0
        + shots_h
        + 12.0
        + p.hints.len() as f32 * 15.0
        + 12.0
        + note_h.max(22.0))
    .min(floor - py + 8.0);
    let mut panel = out.batch();
    panel.rect(px, py, pw, ph);
    out.fill(panel, [0.05, 0.07, 0.14, 0.88]);
    let mut y = py + 12.0;
    let mut head = out.batch();
    let range = if p.rows.len() > rows.len() { format!("   {}-{} OF {}", first + 1, last, p.rows.len()) } else { String::new() };
    head.text(px + 14.0, y, 14.0, &format!("HAUL {}{}", p.rows.len(), range), 1.0);
    out.fill(head, with(acc, 0.98));
    y += 26.0;
    if rows.is_empty() {
        let mut b = out.batch();
        b.text(px + 14.0, y, 11.0, "EMPTY - KILL SOMETHING OR PRESS F4", 1.0);
        out.fill(b, [0.7, 0.75, 0.85, 0.8]);
        y += 19.0;
    }
    for (label, rarity, selected, syn) in rows {
        let c = rarity_rgb(*rarity);
        let mut chip = out.batch();
        chip.rect(px + 12.0, y - 1.0, 6.0, 15.0);
        out.fill(chip, [c[0], c[1], c[2], 0.95]);
        if syn.is_some() {
            // the element's own colour, a second chip at the right of the row
            let e = crate::garage::element_rgb(*syn);
            let mut ec = out.batch();
            ec.rect(px + pw - 22.0, y - 1.0, 8.0, 15.0);
            out.fill(ec, [e[0], e[1], e[2], 0.95]);
        }
        let mut b = out.batch();
        b.text(px + 26.0, y, if *selected { 13.0 } else { 11.0 }, label, 1.0);
        out.fill(b, if *selected { with(acc, 0.98) } else { [0.82, 0.88, 0.95, 0.88] });
        y += 19.0;
    }
    y += 12.0;
    for line in &summary {
        if y > bottom - 14.0 {
            break;
        }
        let mut b = out.batch();
        b.text(px + 14.0, y, 11.0, line, 1.0);
        out.fill(b, if line.starts_with('!') { [1.0, 0.45, 0.4, 0.95] } else { [0.85, 0.92, 1.0, 0.92] });
        y += 17.0;
    }
    if !p.stats.is_empty() {
        y += 8.0;
        let half = wrap_w * 0.5;
        let fit = |t: &str, size: f32, room: f32| size.min(size * room / Batch::text_width(t, size).max(1.0));
        for (line, was) in changed.iter().filter_map(|s| s.1.as_ref().map(|w| (&s.0, w))) {
            if y > bottom - STAT {
                break;
            }
            let text = format!("{line}   WAS {}", was.0);
            let mut b = out.batch();
            b.text(px + 14.0, y, fit(&text, 11.0, wrap_w), &text, 1.0);
            out.fill(b, if was.1 { [0.45, 1.0, 0.55, 0.98] } else { [1.0, 0.55, 0.45, 0.98] });
            y += STAT;
        }
        for pair in same.chunks(2) {
            if y > bottom - STAT {
                break;
            }
            let mut b = out.batch();
            for (k, s) in pair.iter().enumerate() {
                b.text(px + 14.0 + k as f32 * half, y, fit(&s.0, 10.0, half - 8.0), &s.0, 1.0);
            }
            out.fill(b, [0.72, 0.86, 0.95, 0.92]);
            y += STAT;
        }
    }
    if !shot_lines.is_empty() {
        y += 8.0;
        for line in &shot_lines {
            if y > bottom - 14.0 {
                break;
            }
            let mut b = out.batch();
            b.text(px + 14.0, y, 11.0, line, 1.0);
            out.fill(b, [1.0, 0.82, 0.45, 0.95]);
            y += 17.0;
        }
    }
    y += 12.0;
    for line in &p.hints {
        if y > bottom - 12.0 {
            break;
        }
        let mut b = out.batch();
        b.text(px + 14.0, y, 9.0, line, 1.0);
        out.fill(b, with(sec, 0.6));
        y += 15.0;
    }
    y = (y + 10.0).min(bottom + 10.0);
    for line in &note {
        let mut b = out.batch();
        b.text(px + 14.0, y, NOTE, line, 1.0);
        out.fill(b, with(acc, 0.98));
        y += NOTE + 5.0;
    }
}

/// The detail may carry several lines (location and rarity, then the tile's settings and what it carried)
pub(super) fn inspector(out: &mut Canvas, f: &HudFrame) {
    let h = out.h;
    let acc = f.theme.accent();
    let Some((title, detail)) = &f.inspector else { return };
    let lines: Vec<&str> = detail.split('\n').collect();
    let (pw, ph) = (440.0, 44.0 + lines.len() as f32 * 17.0);
    let (px, py) = match (&f.flat, f.garage_cross) {
        (Some(fl), Some(c)) => ((c[0] + 22.0).min(fl.region[2] - pw - 8.0).max(8.0), (c[1] + 22.0).min(h - ph - 8.0).max(8.0)),
        _ => (24.0, h - 48.0 - ph),
    };
    let mut panel = out.batch();
    panel.rect(px, py, pw, ph);
    out.fill(panel, [0.05, 0.07, 0.14, 0.85]);
    let mut t = out.batch();
    t.text(px + 14.0, py + 12.0, 17.0, title, 1.0);
    out.fill(t, with(acc, 0.98));
    for (i, line) in lines.iter().enumerate() {
        let mut d = out.batch();
        d.text(px + 14.0, py + 40.0 + i as f32 * 17.0, 12.0, line, 1.0);
        out.fill(d, [0.85, 0.9, 0.97, 0.95]);
    }
}

/// Drawn last, over the tiles and panels, or the hexes would hide it
pub(super) fn crosshair(out: &mut Canvas, f: &HudFrame) {
    let (Some(pos), false) = (f.garage_cross, f.pointer_shown) else { return };
    garage_cross(out, pos);
}

/// The garage crosshair at a point: a dark outline under a bright core so it reads on any plate colour.
pub(super) fn garage_cross(out: &mut Canvas, [cx, cy]: [f32; 2]) {
    // A dark outline under a bright core so it reads on any plate colour: a ring, a cross with a gap in the middle, and a dot.
    let (arm, gap) = (16.0, 5.0);
    let mut shade = out.batch();
    shade.ring(cx, cy, 11.0, 5.0, 28);
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        shade.line(cx + dx * gap, cy + dy * gap, cx + dx * arm, cy + dy * arm, 5.0);
    }
    shade.ring(cx, cy, 1.5, 4.0, 10);
    out.fill(shade, [0.0, 0.0, 0.0, 0.85]);
    let mut c = out.batch();
    c.ring(cx, cy, 11.0, 2.0, 28);
    for (dx, dy) in [(1.0, 0.0), (-1.0, 0.0), (0.0, 1.0), (0.0, -1.0)] {
        c.line(cx + dx * gap, cy + dy * gap, cx + dx * arm, cy + dy * arm, 2.0);
    }
    c.ring(cx, cy, 1.5, 2.0, 10);
    out.fill(c, [1.0, 0.96, 0.55, 1.0]);
}
