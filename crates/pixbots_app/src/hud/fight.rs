//! The fight: status, gauges, reticle, minimap, boss bar and what hurt you.

use super::*;

/// The first-person canopy.
pub(super) fn cockpit_frame(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    if f.cockpit {
        // A plain dark canopy frame: top and bottom bars, side pillars, a thin highlight along the inner edge.
        let mut b = out.batch();
        b.rect(0.0, 0.0, w, h * 0.10);
        b.rect(0.0, h * 0.82, w, h * 0.18);
        b.rect(0.0, 0.0, w * 0.06, h);
        b.rect(w * 0.94, 0.0, w * 0.06, h);
        out.fill(b, [0.10, 0.11, 0.13, 0.96]);
        let mut e = out.batch();
        e.line(w * 0.06, h * 0.10, w * 0.94, h * 0.10, 1.0);
        e.line(w * 0.06, h * 0.82, w * 0.94, h * 0.82, 1.0);
        out.fill(e, [0.45, 0.55, 0.65, 0.9]);
    }
}

/// Hairline frame and a fine crosshair for the zoom lens (very light line weight).
pub(super) fn zoom_lens(out: &mut Canvas, f: &HudFrame) {
    let acc = f.theme.accent();
    let Some([x, y, iw, ih]) = f.inset else { return };
    let mut edge = out.batch();
    edge.line(x, y, x + iw, y, 1.0);
    edge.line(x, y + ih, x + iw, y + ih, 1.0);
    edge.line(x, y, x, y + ih, 1.0);
    edge.line(x + iw, y, x + iw, y + ih, 1.0);
    out.fill(edge, with(acc, 0.75));
    let (cx, cy) = (x + iw * 0.5, y + ih * 0.5);
    let mut cross = out.batch();
    cross.line(cx - 14.0, cy, cx - 4.0, cy, 1.0);
    cross.line(cx + 4.0, cy, cx + 14.0, cy, 1.0);
    cross.line(cx, cy - 14.0, cx, cy - 4.0, 1.0);
    cross.line(cx, cy + 4.0, cx, cy + 14.0, 1.0);
    out.fill(cross, with(acc, 0.85));
}

/// The ticks round the aim when a shot lands.
pub(super) fn hit_marker(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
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
        let mut m = out.batch();
        for (sx, sy) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            m.line(cx + sx * near * 0.7, cy + sy * near * 0.7, cx + sx * far * 0.7, cy + sy * far * 0.7, (if kill { 3.0 } else { 2.0 }) * res);
        }
        out.fill(m, if kill { [1.0, 0.35, 0.30, alpha.clamp(0.0, 1.0)] } else { [1.0, 1.0, 1.0, alpha.clamp(0.0, 1.0) * 0.9] });
    }
}

/// Integrity bar (top left): a hairline frame with a fill that turns red when the core is in danger.
pub(super) fn run_status(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
    let (true, Some(g)) = (f.show_reticle, f.game) else { return };
    let mut frame = out.batch();
    let (bx, by, bw, bh) = (24.0, 24.0, 230.0, 9.0);
    frame.line(bx, by, bx + bw, by, 1.0);
    frame.line(bx, by + bh, bx + bw, by + bh, 1.0);
    frame.line(bx, by, bx, by + bh, 1.0);
    frame.line(bx + bw, by, bx + bw, by + bh, 1.0);
    out.fill(frame, with(acc, 0.7));
    let mut fill = out.batch();
    fill.rect(bx + 2.0, by + 2.0, (bw - 4.0) * g.integrity.clamp(0.0, 1.0), bh - 4.0);
    out.fill(fill, if g.integrity < 0.35 { [1.0, 0.30, 0.25, 0.85] } else { with(acc, 0.5) });
    if let Some(sh) = g.shield {
        let mut bar = out.batch();
        bar.rect(bx, by + 12.0, bw * sh.clamp(0.0, 1.0), 4.0);
        out.fill(bar, [0.35, 0.65, 1.0, 0.85]);
    }
    if let Some(l) = &f.run_label {
        let mut rl = out.batch();
        rl.text(bx, 8.0, 9.0, l, 1.0);
        out.fill(rl, with(sec, 0.9));
    }
    // buff chips (top left, under the integrity bar) and the capture readout while standing in a ring
    let mut cy = 46.0;
    for (label, col, left, full) in &f.chips {
        let text = format!("{label}  {:.0}S", left.ceil());
        let tw = Batch::text_width(&text, 11.0) + 20.0;
        let mut back = out.batch();
        back.rect(24.0, cy, tw, 22.0);
        out.fill(back, [0.05, 0.07, 0.14, 0.82]);
        let mut bar = out.batch();
        bar.rect(24.0, cy + 19.0, tw * (left / full).clamp(0.0, 1.0), 3.0);
        out.fill(bar, [col[0], col[1], col[2], 0.95]);
        let mut t = out.batch();
        t.text(34.0, cy + 5.0, 11.0, &text, 1.0);
        out.fill(t, [col[0], col[1], col[2], 0.98]);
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
        let mut back = out.batch();
        back.rect(24.0, card_y, cw, ch);
        out.fill(back, [0.05, 0.08, 0.14, 0.80]);
        let mut hdr = out.batch();
        hdr.text(34.0, card_y + 5.0, 10.0, "CONTROLS (F10: HIDE)", 1.0);
        out.fill(hdr, with(acc, 0.95));
        for (i, line) in f.loot.controls_card.iter().enumerate() {
            let mut lt = out.batch();
            lt.text(34.0, card_y + 20.0 + i as f32 * 14.0, 10.0, line, 1.0);
            out.fill(lt, [0.90, 0.95, 1.0, 0.95]);
        }
    }
    if let Some((label, col, p)) = &f.capture {
        let (bw, bx, by) = (320.0, w * 0.5 - 160.0, h - 120.0);
        let mut back = out.batch();
        back.rect(bx, by, bw, 34.0);
        out.fill(back, [0.05, 0.07, 0.14, 0.85]);
        let mut fill = out.batch();
        fill.rect(bx + 3.0, by + 24.0, (bw - 6.0) * p.clamp(0.0, 1.0), 7.0);
        out.fill(fill, [col[0], col[1], col[2], 0.95]);
        let mut t = out.batch();
        t.text(bx + 12.0, by + 6.0, 12.0, label, 1.0);
        out.fill(t, [col[0], col[1], col[2], 0.98]);
    }
    // Lives (top centre, left of the wave number) and the reboot countdown while the core is down.
    if g.lives > 0 {
        let mut lv = out.batch();
        let t = format!("LIVES {}", g.lives);
        lv.text(w * 0.5 - 130.0 - Batch::text_width(&t, 12.0) * 0.5, 22.0, 12.0, &t, 1.0);
        out.fill(lv, if g.lives == 1 { [1.0, 0.30, 0.25, 0.9] } else { with(sec, 0.9) });
    }
    if g.reboot > 0.0 {
        let t = format!("CORE REBOOTING  {:.1}", g.reboot);
        let mut rb = out.batch();
        rb.text(w * 0.5 - Batch::text_width(&t, 18.0) * 0.5, h * 0.4, 18.0, &t, 1.5);
        out.fill(rb, [1.0, 0.72, 0.20, 0.95]);
    }
    // Damage paper doll (left, middle): one box per region, green to red as it is shot away, grey when lost.
    let (dx, dy, k) = (24.0, h * 0.5 - 40.0, 0.9);
    for (i, bx, by, bw, bh) in DOLL_BOXES {
        let c = doll_rgb(g.regions[i]);
        let mut frame = out.batch();
        let (x0, y0, x1, y1) = (dx + bx * k, dy + by * k, dx + (bx + bw) * k, dy + (by + bh) * k);
        for (a, b, c2, d) in [(x0, y0, x1, y0), (x0, y1, x1, y1), (x0, y0, x0, y1), (x1, y0, x1, y1)] {
            frame.line(a, b, c2, d, 1.0);
        }
        out.fill(frame, [c[0], c[1], c[2], 0.9]);
        let mut fill = out.batch();
        let fh = (y1 - y0 - 3.0) * g.regions[i].clamp(0.0, 1.0);
        fill.rect(x0 + 1.5, y1 - 1.5 - fh, x1 - x0 - 3.0, fh);
        out.fill(fill, [c[0], c[1], c[2], 0.55]);
    }
    // Wave number (top centre, large), enemies left under it with a small marker, score (top right).
    let digit_w = |h: f32, n: u32| -> f32 { n.to_string().len() as f32 * (h * 0.85) - h * 0.35 };
    let mut wave = out.batch();
    let wh = 26.0;
    wave.number(w * 0.5 - digit_w(wh, g.wave) * 0.5, 16.0, wh, g.wave as i32, 1.0);
    out.fill(wave, with(acc, 0.9));
    let mut en = out.batch();
    let eh = 14.0;
    let ex = w * 0.5 - digit_w(eh, g.enemies) * 0.5 + 8.0;
    en.number(ex, 56.0, eh, g.enemies as i32, 1.0);
    out.fill(en, with(sec, 0.9));
    let mut marker = out.batch();
    marker.rect(ex - 16.0, 59.0, 7.0, 7.0);
    out.fill(marker, [1.0, 0.35, 0.30, 0.9]);
    if let Some((name, blurb)) = g.rule {
        let card = format!("HOUSE RULE: {name}");
        let mut r = out.batch();
        r.text(w * 0.5 - Batch::text_width(&card, 13.0) * 0.5, 84.0, 13.0, &card, 1.0);
        out.fill(r, with(acc, 0.95));
        let mut b = out.batch();
        b.text(w * 0.5 - Batch::text_width(blurb, 11.0) * 0.5, 104.0, 11.0, blurb, 1.0);
        out.fill(b, with(sec, 0.8));
    }
    let mut sc = out.batch();
    let sh = 16.0;
    sc.number(w - 24.0 - digit_w(sh, g.score), 20.0, sh, g.score as i32, 1.0);
    out.fill(sc, with(acc, 0.75));
}

/// Minimap (top right, under the score): the table from above, north up.
pub(super) fn minimap(out: &mut Canvas, f: &HudFrame) {
    let w = out.w;
    let acc = f.theme.accent();
    let (true, Some(m)) = (f.show_reticle || f.carrier_bar.is_some(), &f.minimap) else { return };
    let [mx, my, sz, _] = minimap_rect(w);
    let (sx, sy) = (sz / (m.half[0] * 2.0).max(1.0), sz / (m.half[1] * 2.0).max(1.0));
    let at = |x: f32, z: f32| (mx + sz * 0.5 + x * sx, my + sz * 0.5 + z * sy);
    let mut back = out.batch();
    back.rect(mx, my, sz, sz);
    out.fill(back, [0.04, 0.06, 0.12, 0.6]);
    let mut frame = out.batch();
    for (a, b, c, d) in [(mx, my, mx + sz, my), (mx, my + sz, mx + sz, my + sz), (mx, my, mx, my + sz), (mx + sz, my, mx + sz, my + sz)] {
        frame.line(a, b, c, d, 1.0);
    }
    out.fill(frame, with(acc, 0.7));
    for (c, r, col, p) in &m.zones {
        let (zx, zy) = at(c[0], c[1]);
        let mut ring = out.batch();
        ring.ring(zx, zy, (r * sx).max(3.0), 1.5, 20);
        out.fill(ring, [col[0], col[1], col[2], 0.55 + 0.4 * p]);
    }
    for (c, lava, hot) in &m.vents {
        let (vx, vy) = at(c[0], c[1]);
        let mut vd = out.batch();
        vd.rect(vx - 2.0, vy - 2.0, 4.0, 4.0);
        let col = if *lava { [1.0, 0.5, 0.15] } else { [0.8, 0.92, 1.0] };
        out.fill(vd, [col[0], col[1], col[2], if *hot { 1.0 } else { 0.45 }]);
    }
    if let Some(c) = m.marker {
        let (kx, ky) = at(c[0], c[1]);
        let (kx, ky) = (kx.clamp(mx + 4.0, mx + sz - 4.0), ky.clamp(my + 4.0, my + sz - 4.0));
        let mut mk = out.batch();
        mk.ring(kx, ky, 5.0, 2.0, 12);
        out.fill(mk, [0.2, 1.0, 0.4, 1.0]);
    }
    let mut own = out.batch();
    for p in &m.friends {
        let (x, y) = at(p[0], p[1]);
        own.rect(x - 2.0, y - 2.0, 4.0, 4.0);
    }
    out.fill(own, [0.35, 0.8, 1.0, 1.0]);
    let mut dots = out.batch();
    for e in &m.enemies {
        let (ex, ey) = at(e[0], e[1]);
        if ex > mx && ex < mx + sz && ey > my && ey < my + sz {
            dots.rect(ex - 1.5, ey - 1.5, 3.0, 3.0);
        }
    }
    out.fill(dots, [1.0, 0.35, 0.30, 0.9]);
    if let Some(t) = m.target {
        let (tx, ty) = at(t[0], t[1]);
        let mut lock = out.batch();
        lock.ring(tx.clamp(mx + 5.0, mx + sz - 5.0), ty.clamp(my + 5.0, my + sz - 5.0), 5.0, 1.5, 12);
        out.fill(lock, [1.0, 0.95, 0.4, 1.0]);
    }
    let (px, py) = at(m.player[0], m.player[1]);
    let (sn, cs) = m.player[2].sin_cos();
    let mut me = out.batch();
    me.rect(px - 2.5, py - 2.5, 5.0, 5.0);
    me.line(px, py, px + sn * 9.0, py - cs * 9.0, 1.5);
    out.fill(me, [0.95, 0.95, 1.0, 0.95]);
}

/// An arrow at `(ax, ay)` pointing along `ang` (radians, 0 = right).
fn arrow(a: &mut Batch, [ax, ay]: [f32; 2], ang: f32) {
    let (c, s) = (ang.cos(), ang.sin());
    let (tx, ty) = (ax + c * 16.0, ay + s * 16.0);
    a.line(ax - c * 16.0, ay - s * 16.0, tx, ty, 3.0);
    a.line(tx, ty, tx - (c * 0.8 - s * 0.6) * 14.0, ty - (s * 0.8 + c * 0.6) * 14.0, 3.0);
    a.line(tx, ty, tx - (c * 0.8 + s * 0.6) * 14.0, ty - (s * 0.8 - c * 0.6) * 14.0, 3.0);
}

/// The enemy the player has locked: brackets round it, its name, distance and health under them; an arrow while it is out of view.
pub(super) fn target(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let (true, Some(t)) = (f.show_reticle, &f.target) else { return };
    let red = [1.0, 0.36, 0.26, 0.95];
    let mut b = out.batch();
    let (cx, below) = if let Some(ang) = t.arrow {
        arrow(&mut b, t.at, ang);
        (t.at[0], t.at[1] + 26.0)
    } else {
        let r = t.half.clamp(14.0, h * 0.3);
        let e = r + 2.0;
        let [x, y] = [t.at[0].clamp(e, (w - e).max(e)), t.at[1].clamp(e, (h - e).max(e))];
        let k = r * 0.35;
        for (sx, sy) in [(-1.0, -1.0), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
            let (px, py) = (x + sx * r, y + sy * r);
            b.line(px, py, px - sx * k, py, 2.0);
            b.line(px, py, px, py - sy * k, 2.0);
        }
        (x, y + r + 8.0)
    };
    out.fill(b, red);
    let text = format!("{}  {:.0} M", t.name, t.dist);
    let tw = Batch::text_width(&text, 11.0).max(90.0);
    // the words stay on the screen, wherever the enemy is
    let (tx, ty) = (cx.clamp(tw * 0.5 + 8.0, (w - tw * 0.5 - 8.0).max(tw * 0.5 + 8.0)), below.min(h - 44.0));
    let mut l = out.batch();
    l.text(tx - Batch::text_width(&text, 11.0) * 0.5, ty, 11.0, &text, 1.2);
    if !t.missiles {
        let no = "STEALTH: MISSILES CANNOT HOLD IT";
        l.text((tx - Batch::text_width(no, 9.0) * 0.5).max(4.0), ty + 26.0, 9.0, no, 1.0);
    }
    out.fill(l, [1.0, 0.85, 0.78, 0.95]);
    let mut back = out.batch();
    back.rect(tx - 45.0, ty + 16.0, 90.0, 5.0);
    out.fill(back, [0.03, 0.03, 0.06, 0.8]);
    let mut left = out.batch();
    left.rect(tx - 45.0, ty + 16.0, 90.0 * t.left.clamp(0.0, 1.0), 5.0);
    out.fill(left, red);
}

/// The locked enemy at the top in the middle: its name, what is left of it and what it is doing (the owner, 2027-01-01).
pub(super) fn target_panel(out: &mut Canvas, f: &HudFrame) {
    let (true, Some(t)) = (f.show_reticle, &f.target) else { return };
    let cx = out.w * 0.5;
    let y = if f.boss.is_some() { 90.0 } else { 34.0 }; // under the wave line, or the boss's own bar
    let left = t.left.clamp(0.0, 1.0);
    let name = format!("{}   {:.0}%", t.name, (left * 100.0).ceil());
    let doing = t.doing.iter().take(4).map(String::as_str).collect::<Vec<_>>().join("  +  ");
    let (nw, dw) = (Batch::text_width(&name, 14.0), Batch::text_width(&doing, 10.0));
    let bw = nw.max(dw).max(220.0) + 24.0;
    let mut back = out.batch();
    back.rect(cx - bw * 0.5, y, bw, 54.0);
    out.fill(back, [0.03, 0.03, 0.06, 0.66]);
    let mut n = out.batch();
    n.text(cx - nw * 0.5, y + 6.0, 14.0, &name, 1.4);
    out.fill(n, [1.0, 0.88, 0.80, 0.97]);
    let mut track = out.batch();
    track.rect(cx - bw * 0.5 + 12.0, y + 26.0, bw - 24.0, 6.0);
    out.fill(track, [0.25, 0.10, 0.10, 0.85]);
    let mut bar = out.batch();
    bar.rect(cx - bw * 0.5 + 12.0, y + 26.0, (bw - 24.0) * left, 6.0);
    out.fill(bar, [1.0, 0.36, 0.26, 0.95]);
    let mut d = out.batch();
    d.text(cx - dw * 0.5, y + 38.0, 10.0, &doing, 1.1);
    let warn = t.doing.first().is_some_and(|s| s.starts_with("WARNING") || s == "CHARGING");
    out.fill(d, if warn { [1.0, 0.85, 0.2, 1.0] } else { [0.85, 0.92, 1.0, 0.95] });
}

/// The way to the extraction marker, or the seconds until it is up.
pub(super) fn extraction(out: &mut Canvas, f: &HudFrame) {
    let w = out.w;
    let acc = f.theme.accent();
    let (true, Some(x)) = (f.show_reticle, f.extract) else { return };
    let green = [0.2, 1.0, 0.4, 0.95];
    let text = match x.arrow {
        None => format!("EXTRACTION IN {:.0}S", x.left.ceil()),
        Some((_, _, d, _)) if x.optional => format!("GARAGE EXIT (OPTIONAL): {:.0} M", d),
        Some((_, _, d, _)) => format!("EXTRACT: {:.0} M", d),
    };
    let mut t = out.batch();
    t.text(w * 0.5 - Batch::text_width(&text, 13.0) * 0.5, 128.0, 13.0, &text, 1.0);
    out.fill(t, if x.arrow.is_some() { green } else { with(acc, 0.85) });
    if let Some(([ax, ay], ang, _, onscreen)) = x.arrow {
        let mut a = out.batch();
        if onscreen {
            // a green chevron over the marker
            a.line(ax - 14.0, ay - 30.0, ax, ay - 12.0, 3.0);
            a.line(ax + 14.0, ay - 30.0, ax, ay - 12.0, 3.0);
        } else {
            arrow(&mut a, [ax, ay], ang);
        }
        out.fill(a, green);
    }
}

/// Jumpjet fuel: a hairline vertical bar beside the throttle gauge, turning red when nearly empty.
pub(super) fn fuel_gauge(out: &mut Canvas, f: &HudFrame) {
    let h = out.h;
    let acc = f.theme.accent();
    let (true, Some(fuel)) = (f.show_reticle, f.fuel) else { return };
    let (fx, fh) = (34.0 + 84.0, 130.0);
    let fy = h - 46.0 - fh;
    let mut frame = out.batch();
    for (x0, y0, x1, y1) in [(fx, fy, fx, fy + fh), (fx + 9.0, fy, fx + 9.0, fy + fh), (fx, fy, fx + 9.0, fy), (fx, fy + fh, fx + 9.0, fy + fh)] {
        frame.line(x0, y0, x1, y1, 1.0);
    }
    out.fill(frame, with(acc, 0.7));
    let mut fill = out.batch();
    let fh2 = (fh - 4.0) * fuel.clamp(0.0, 1.0);
    fill.rect(fx + 2.0, fy + fh - 2.0 - fh2, 5.0, fh2);
    out.fill(fill, if fuel < 0.2 { [1.0, 0.30, 0.25, 0.85] } else { with(acc, 0.5) });
    let mut ic = out.batch();
    ic.text(fx - 1.0, fy + fh + 6.0, 10.0, "JET", 1.0);
    out.fill(ic, with(acc, 0.7));
}

/// Hairline throttle gauge, bottom left: the filled bar is the engine-power setting from the zero line, the long tick is actual speed.
pub(super) fn engine_gauge(out: &mut Canvas, f: &HudFrame) {
    let h = out.h;
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
    let (true, Some((lever, speed))) = (f.show_reticle, f.gauge) else { return };
    let (gx, gh) = (34.0, 130.0);
    let gy = h - 46.0 - gh;
    let (lo, hi) = (-0.4f32, 1.0f32);
    let at = |v: f32| gy + gh - (v.clamp(lo, hi) - lo) / (hi - lo) * gh;
    let mut frame = out.batch();
    frame.line(gx, gy, gx, gy + gh, 1.0);
    frame.line(gx + 12.0, gy, gx + 12.0, gy + gh, 1.0);
    frame.line(gx, gy, gx + 12.0, gy, 1.0);
    frame.line(gx, gy + gh, gx + 12.0, gy + gh, 1.0);
    frame.line(gx - 5.0, at(0.0), gx + 17.0, at(0.0), 1.0);
    out.fill(frame, with(acc, 0.7));
    let mut fill = out.batch();
    let (y0, y1) = (at(0.0), at(lever));
    fill.rect(gx + 2.0, y0.min(y1), 8.0, (y0 - y1).abs().max(1.0));
    out.fill(fill, with(acc, 0.4));
    let mut tick = out.batch();
    tick.line(gx - 7.0, at(speed), gx + 19.0, at(speed), 1.0);
    out.fill(tick, with(sec, 0.9));
    // Numbers: engine power (percent) beside the setting mark, actual speed (km/h) under the gauge in the contrasting colour.
    let mut pw = out.batch();
    pw.number(gx + 24.0, at(lever) - 7.0, 14.0, (lever * 100.0).round() as i32, 1.0);
    out.fill(pw, with(acc, 0.9));
    let mut sp = out.batch();
    sp.number(gx - 2.0, gy + gh + 10.0, 14.0, (speed * pixbots_sim::MAX_SPEED * 3.6).round() as i32, 1.0);
    out.fill(sp, with(sec, 0.9));
}

/// Damage numbers over the bots, and the red edge and arcs when you are hit.
pub(super) fn hits_and_numbers(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    if f.show_reticle {
        // damage numbers over the bots they hit
        for (at, text, th, col) in &f.numbers {
            let mut b = out.batch();
            b.text(at[0] - Batch::text_width(text, *th) * 0.5, at[1] - th * 0.5, *th, text, if *th > 16.0 { 1.6 } else { 1.2 });
            out.fill(b, *col);
        }
        // hurt: a red edge round the screen for a moment, pulsing slowly when the body is nearly gone, and an arc toward each hit
        let edge = (f.hurt_edge * 0.18).max(f.low_pulse * 0.16);
        if edge > 0.01 {
            for (k, a) in [(0.0f32, 1.0f32), (10.0, 0.5), (20.0, 0.22)] {
                let mut e = out.batch();
                let t = 10.0;
                e.rect(k, k, w - 2.0 * k, t);
                e.rect(k, h - k - t, w - 2.0 * k, t);
                e.rect(k, k + t, t, h - 2.0 * k - 2.0 * t);
                e.rect(w - k - t, k + t, t, h - 2.0 * k - 2.0 * t);
                out.fill(e, [0.85, 0.08, 0.05, edge * a]);
            }
        }
        for (at, a) in &f.hurt {
            // a short solid arc, thickest in the middle, toward the hit
            let (dx, dy) = (at[0] - w * 0.5, at[1] - h * 0.5);
            let r = dx.hypot(dy);
            for k in -10i32..=10 {
                let ang = dy.atan2(dx) + k as f32 * 0.012;
                let s = 9.0 - (k.abs() as f32) * 0.5;
                let mut b = out.batch();
                b.rect(w * 0.5 + ang.cos() * r - s * 0.5, h * 0.5 + ang.sin() * r - s * 0.5, s, s);
                out.fill(b, [1.0, 0.2, 0.1, (a * 0.85 * (1.0 - k.abs() as f32 / 12.0)).clamp(0.0, 1.0)]);
            }
        }
    }
}

/// The boss bar (the report, item 15): wide across the top, notches at two thirds and one third, the last blows as a pale chip
pub(super) fn boss_bar(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let (true, Some((name, hp, chip, card))) = (f.show_reticle, &f.boss) else { return };
    let (bw, bh) = ((w * 0.5).min(640.0), 12.0);
    let (bx, by) = (w * 0.5 - bw * 0.5, 64.0);
    let mut back = out.batch();
    back.rect(bx - 3.0, by - 3.0, bw + 6.0, bh + 6.0);
    out.fill(back, [0.03, 0.03, 0.06, 0.8]);
    let mut ch = out.batch();
    ch.rect(bx, by, bw * chip.clamp(0.0, 1.0), bh);
    out.fill(ch, [1.0, 0.92, 0.8, 0.85]);
    let mut fill = out.batch();
    fill.rect(bx, by, bw * hp.clamp(0.0, 1.0), bh);
    out.fill(fill, [0.92, 0.22, 0.14, 0.95]);
    let mut notch = out.batch();
    for k in [1.0 / 3.0, 2.0 / 3.0] {
        notch.rect(bx + bw * k - 1.5, by - 4.0, 3.0, bh + 8.0);
    }
    out.fill(notch, [0.03, 0.03, 0.06, 0.9]);
    let mut t = out.batch();
    t.text(w * 0.5 - Batch::text_width(name, 11.0) * 0.5, by - 18.0, 11.0, name, 1.2);
    out.fill(t, [1.0, 0.85, 0.75, 0.95]);
    if *card > 0.01 {
        // the intro card: the name, big, low in the middle of the screen
        let th = (h / 768.0).clamp(0.8, 2.0) * 34.0;
        let mut c = out.batch();
        c.text(w * 0.5 - Batch::text_width(name, th) * 0.5, h * 0.30, th, name, 3.0);
        out.fill(c, [1.0, 0.82, 0.68, *card]);
        let sub = "BIG, CROSS AND ON YOUR TABLE";
        let mut s2 = out.batch();
        s2.text(w * 0.5 - Batch::text_width(sub, 12.0) * 0.5, h * 0.30 + th + 12.0, 12.0, sub, 1.2);
        out.fill(s2, [0.95, 0.6, 0.5, *card * 0.9]);
    }
}

/// The death screen (the report, item 20): what hurt you most, so the next try can answer it; a key starts it again
pub(super) fn death_report(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let Some(parts) = &f.down else { return };
    let pw = 380.0;
    let (px, py) = (w * 0.5 - pw * 0.5, h * 0.30);
    let mut back = out.batch();
    back.rect(px, py, pw, 70.0 + parts.len() as f32 * 24.0);
    out.fill(back, [0.10, 0.02, 0.03, 0.82]);
    let title = "WHAT HURT YOU";
    let mut t = out.batch();
    t.text(w * 0.5 - Batch::text_width(title, 15.0) * 0.5, py + 12.0, 15.0, title, 1.5);
    out.fill(t, [1.0, 0.55, 0.45, 0.95]);
    for (k, (label, share)) in parts.iter().enumerate() {
        let y = py + 42.0 + k as f32 * 24.0;
        let mut bar = out.batch();
        bar.rect(px + 130.0, y + 2.0, (pw - 190.0) * share.clamp(0.0, 1.0), 10.0);
        out.fill(bar, [0.95, 0.35, 0.25, 0.85]);
        let mut l = out.batch();
        l.text(px + 16.0, y, 11.0, label, 1.0);
        let pct = format!("{:.0}%", share * 100.0);
        l.text(px + pw - 16.0 - Batch::text_width(&pct, 11.0), y, 11.0, &pct, 1.0);
        out.fill(l, [1.0, 0.9, 0.85, 0.95]);
    }
}

/// The end-of-wave tally: a panel in the upper middle, each line counting up in turn
pub(super) fn wave_tally(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
    let (true, Some((title, lines))) = (f.show_reticle, &f.tally) else { return };
    let pw = 360.0;
    let ph = 46.0 + lines.len() as f32 * 26.0;
    // (above the cards' question when cards are up)
    let top = if f.loot.draft.is_empty() { h * 0.22 } else { (crate::draft::card_rects(w, h, f.loot.draft.len())[0][1] - 44.0 - ph).min(h * 0.22) };
    let (px, py) = (w * 0.5 - pw * 0.5, top);
    let a = lines.first().map_or(0.0, |l| l.3).max(0.35);
    let mut back = out.batch();
    back.rect(px, py, pw, ph);
    out.fill(back, [0.04, 0.06, 0.12, 0.78 * a]);
    let mut t = out.batch();
    t.text(w * 0.5 - Batch::text_width(title, 16.0) * 0.5, py + 12.0, 16.0, title, 1.6);
    out.fill(t, with(acc, a));
    for (k, (label, value, col, al)) in lines.iter().enumerate() {
        let y = py + 44.0 + k as f32 * 26.0;
        let mut l = out.batch();
        l.text(px + 18.0, y, 12.0, label, 1.0);
        out.fill(l, with(sec, 0.8 * al));
        let mut v = out.batch();
        let th = if label == "LOOT" { 11.0 } else { 14.0 };
        v.text(px + pw - 18.0 - Batch::text_width(value, th), y - 1.0, th, value, 1.3);
        out.fill(v, [col[0], col[1], col[2], *al]);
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
                let mut burst = out.batch();
                burst.rect(cx - half - grow, cy - grow, 2.0 * (half + grow), ch + 2.0 * grow);
                out.fill(burst, [col[0], col[1], col[2], (if *rarity >= 3 { 0.55 } else { 0.35 }) * flash * fade]);
            }
            let mut back = out.batch();
            back.rect(cx - half, cy, 2.0 * half, ch);
            out.fill(back, [0.04, 0.05, 0.10, 0.92 * fade]);
            let mut band = out.batch();
            band.rect(cx - half, cy, 2.0 * half, 5.0);
            band.rect(cx - half, cy + ch - 3.0, 2.0 * half, 3.0);
            out.fill(band, [col[0], col[1], col[2], fade]);
            if turn >= 1.0 {
                // the name over two lines: the rarity, then what it is
                let (first, rest) = label.split_once(' ').unwrap_or((label.as_str(), ""));
                for (i, (line, size)) in [(first, 10.0f32), (rest, 11.0f32)].iter().enumerate() {
                    let size = if Batch::text_width(line, *size) > cw - 14.0 { *size * (cw - 14.0) / Batch::text_width(line, *size) } else { *size };
                    let mut t = out.batch();
                    t.text(cx - Batch::text_width(line, size) * 0.5, cy + 17.0 + i as f32 * 20.0, size, line, if i == 1 { 1.2 } else { 1.0 });
                    out.fill(t, if i == 0 { [col[0], col[1], col[2], fade] } else { [0.95, 0.96, 1.0, fade] });
                }
                if flash > 0.0 {
                    let mut white = out.batch();
                    white.rect(cx - half, cy, 2.0 * half, ch);
                    out.fill(white, [1.0, 1.0, 1.0, 0.6 * flash * fade]);
                }
            }
        }
    }
}

/// Power-ups held, bottom right: the selected one bigger and marked, each in its own colour, the keys and the block's last wave under them
pub(super) fn powers(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let sec = f.theme.secondary();
    let (true, Some((slots, note))) = (f.show_reticle, &f.powers) else { return };
    let base = h - 70.0;
    let mut b = out.batch();
    b.text(w - 24.0 - Batch::text_width(note, 10.0), base, 10.0, note, 1.0);
    out.fill(b, with(sec, 0.7));
    for (k, (name, col, sel)) in slots.iter().rev().enumerate() {
        let th = if *sel { 14.0 } else { 11.0 };
        let line = if *sel { format!("> {name}") } else { name.clone() };
        let y = base - 22.0 - k as f32 * 20.0;
        let tw = Batch::text_width(&line, th);
        let mut back = out.batch();
        back.rect(w - 32.0 - tw, y - 4.0, tw + 16.0, th + 8.0);
        out.fill(back, [0.05, 0.07, 0.14, if *sel { 0.85 } else { 0.6 }]);
        let mut t = out.batch();
        t.text(w - 24.0 - tw, y, th, &line, 1.0);
        out.fill(t, [col[0], col[1], col[2], if *sel { 1.0 } else { 0.75 }]);
    }
}

/// The fire groups, top right.
pub(super) fn fire_groups(out: &mut Canvas, f: &HudFrame) {
    let w = out.w;
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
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
            let mut b = out.batch();
            b.text(w - 24.0 - Batch::text_width(line, th), top + k as f32 * 17.0, th, line, 1.0);
            out.fill(b, if *bright { with(acc, 0.95) } else { with(sec, 0.55) });
        }
    }
}

/// The classic weapon roster, bottom right.
pub(super) fn weapon_list(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
    let (true, Some(sel)) = (f.show_reticle, f.weapon) else { return };
    for k in 0..pixbots_sim::WEAPON_COUNT {
        let label = format!("{} {}", k + 1, pixbots_sim::WeaponKind::from_index(k).name());
        let th = if k == sel { 15.0 } else { 11.0 };
        let mut b = out.batch();
        b.text(w - 24.0 - Batch::text_width(&label, th), h - 112.0 + k as f32 * 20.0, th, &label, 1.0);
        out.fill(b, if k == sel { with(acc, 0.95) } else { with(sec, 0.5) });
    }
}

/// Where the aim and the torso point.
/// The reticle inside an enemy jammer's field: its ring breaks up, tears sideways in bands and splits into colours, and static crackles round it (the
/// owner, 2027-01-01). It wanders about as far as the jammer throws the shots.
fn jammed_reticle(out: &mut Canvas, a: [f32; 2], t: [f32; 2], r: f32, k: f32, tick: u32) {
    // noise that holds for a few ticks, so it jerks and does not blur
    let n = |i: u32, hold: u32| {
        let mut x = i.wrapping_mul(0x9E37_79B9) ^ (tick / hold).wrapping_mul(0x85EB_CA6B);
        x = (x ^ (x >> 15)).wrapping_mul(0x2C1B_3C6D);
        x = (x ^ (x >> 12)).wrapping_mul(0x297A_2D39);
        ((x ^ (x >> 15)) & 0xFFFF) as f32 / 32767.5 - 1.0
    };
    let at = [a[0] + n(1, 5) * 14.0 * k, a[1] + n(2, 5) * 9.0 * k];
    let tear = |y: f32| {
        let band = ((y - a[1]) / 9.0).floor() as i32 as u32;
        if n(band.wrapping_add(700), 4) > 1.0 - 1.1 * k {
            n(band.wrapping_add(900), 4) * 22.0 * k
        } else {
            0.0
        }
    };
    let split = 2.0 + 5.0 * k * n(3, 3).abs();
    for (ghost, (dx, col)) in [(-split, [1.0, 0.25, 0.45, 0.6]), (split, [0.25, 0.9, 1.0, 0.6]), (0.0, [0.92, 1.0, 0.95, 0.85])].into_iter().enumerate() {
        let mut b = out.batch();
        let p = |i: u32| {
            let ang = i as f32 / 36.0 * std::f32::consts::TAU;
            let rr = r * (1.0 + 0.22 * k * n(40 + i % 36, 3));
            let y = at[1] + ang.sin() * rr;
            [at[0] + dx + ang.cos() * rr + tear(y), y]
        };
        for i in 0..36 {
            if n(100 + i + 50 * ghost as u32, 4) > 0.75 * k - 1.0 + 0.5 * k {
                let (u, v) = (p(i), p(i + 1));
                b.line(u[0], u[1], v[0], v[1], 1.3);
            }
        }
        out.fill(b, col);
    }
    let mut specks = out.batch();
    for i in 0..(10.0 + 26.0 * k) as u32 {
        let (x, y) = (at[0] + n(200 + i, 2) * (r + 26.0), at[1] + n(300 + i, 2) * (r + 14.0));
        specks.line(x, y, x + 3.0 + 9.0 * n(400 + i, 2).abs(), y, 1.0);
    }
    out.fill(specks, [0.75, 0.9, 1.0, 0.5]);
    let (tx, ty) = (t[0] + n(5, 4) * 6.0 * k, t[1] + n(6, 4) * 6.0 * k);
    let mut torso = out.batch();
    torso.line(tx - 8.0, ty, tx + 8.0, ty, 1.0);
    torso.line(tx, ty - 8.0, tx, ty + 8.0, 1.0);
    out.fill(torso, [1.0, 1.0, 1.0, 0.6]);
}

pub(super) fn reticle(out: &mut Canvas, f: &HudFrame) {
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
    if f.show_reticle {
        if let (Some(a), Some(t)) = (f.aim_px, f.torso_px) {
            // Zoom: the aim ring is wide while the torso is far behind the aim and contracts to a tight ring as they converge.
            let r = 18.0 + (f.lead * 150.0).clamp(0.0, 80.0);
            if let (Some((k, tick)), true) = (f.jam, f.inset.is_none()) {
                return jammed_reticle(out, a, t, r, k, tick);
            }
            let mut ring = out.batch();
            ring.ring(a[0], a[1], r, 1.0, 40);
            for k in 0..4 {
                let ang = k as f32 * std::f32::consts::FRAC_PI_2;
                let (c, s) = (ang.cos(), ang.sin());
                ring.line(a[0] + c * (r + 3.0), a[1] + s * (r + 3.0), a[0] + c * (r + 11.0), a[1] + s * (r + 11.0), 1.0);
            }
            if f.inset.is_none() {
                out.fill(ring, with(acc, 0.85));
            }
            let mut link = out.batch();
            let (dx, dy) = (a[0] - t[0], a[1] - t[1]);
            if (dx * dx + dy * dy).sqrt() > r + 6.0 {
                link.line(t[0], t[1], a[0], a[1], 1.0);
            }
            out.fill(link, [1.0, 1.0, 1.0, 0.35]);
            let mut torso = out.batch();
            torso.line(t[0] - 8.0, t[1], t[0] + 8.0, t[1], 1.0);
            torso.line(t[0], t[1] - 8.0, t[0], t[1] + 8.0, 1.0);
            out.fill(torso, with(sec, 0.85));
        }
    }
}
