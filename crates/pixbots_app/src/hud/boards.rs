//! The tournament board and the War Room.

use super::*;

/// The shop's tournament board: three brackets side by side, the player lit, the player's next opponent marked
pub(super) fn tournament_board(out: &mut Canvas, f: &HudFrame) {
    let (w, h) = (out.w, out.h);
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
    let Some(b) = &f.board else { return };
    let (bw, bh) = ((w - 80.0).min(1100.0), (h - 80.0).min(620.0));
    let (bx, by) = ((w - bw) * 0.5, (h - bh) * 0.5);
    let mut back = out.batch();
    back.rect(bx, by, bw, bh);
    out.fill(back, [0.03, 0.04, 0.09, 0.96]);
    let mut edge = out.batch();
    edge.line(bx, by, bx + bw, by, 2.0);
    edge.line(bx, by + bh, bx + bw, by + bh, 2.0);
    edge.line(bx, by, bx, by + bh, 2.0);
    edge.line(bx + bw, by, bx + bw, by + bh, 2.0);
    out.fill(edge, with(acc, 0.8));
    let mut head = out.batch();
    head.text(bx + 20.0, by + 16.0, 14.0, &b.title, 1.0);
    out.fill(head, with(acc, 0.98));
    let colw = (bw - 40.0) / 3.0;
    let rows = (((bh - 190.0) / 17.0) as usize).max(4);
    for (ci, (name, list)) in b.columns.iter().enumerate() {
        let x = bx + 20.0 + ci as f32 * colw;
        let mut t = out.batch();
        t.text(x, by + 52.0, 12.0, &format!("{} ({})", name, list.len()), 1.0);
        out.fill(t, [0.5, 0.8, 1.0, 0.98]);
        for (k, (who, mark)) in list.iter().take(rows).enumerate() {
            let mut l = out.batch();
            l.text(x, by + 74.0 + k as f32 * 17.0, if *mark > 0 { 12.0 } else { 10.0 }, who, 1.0);
            out.fill(
                l,
                match mark {
                    2 => [1.0, 0.9, 0.35, 1.0],
                    1 => [1.0, 0.5, 0.4, 1.0],
                    _ => [0.82, 0.88, 0.96, 0.9],
                },
            );
        }
        if list.len() > rows {
            let mut m = out.batch();
            m.text(x, by + 74.0 + rows as f32 * 17.0, 10.0, &format!("+{} MORE", list.len() - rows), 1.0);
            out.fill(m, with(sec, 0.6));
        }
    }
    let base = by + bh - 100.0;
    let mut res = out.batch();
    for (k, line) in b.last.iter().rev().take(3).enumerate() {
        res.text(bx + 20.0, base + k as f32 * 15.0, 10.0, line, 1.0);
    }
    if !b.out.is_empty() {
        res.text(bx + 20.0, base - 22.0, 10.0, &format!("OUT: {}", b.out.iter().take(10).cloned().collect::<Vec<_>>().join(", ")), 1.0);
    }
    out.fill(res, [0.7, 0.76, 0.88, 0.95]);
    let mut foot = out.batch();
    foot.text(bx + bw - 20.0 - Batch::text_width(&b.footer, 13.0), by + bh - 30.0, 13.0, &b.footer, 1.0);
    out.fill(foot, with(acc, 0.98));
}

/// The War Room, over everything else in the garage.
pub(super) fn war_room(out: &mut Canvas, f: &HudFrame) {
    let w = out.w;
    let acc = f.theme.accent();
    let sec = f.theme.secondary();
    let Some(wr) = &f.warroom else { return };
    let (pw, px, py) = ((w - 80.0).min(860.0), ((w - 860.0) * 0.5).max(40.0), 60.0);
    let shown = 14usize;
    let sel = wr.rows.iter().position(|r| r.2).unwrap_or(0);
    let first = sel.saturating_sub(shown - 1).min(wr.rows.len().saturating_sub(shown));
    let rows: Vec<&(String, u8, bool)> = wr.rows.iter().skip(first).take(shown).collect();
    let ph = 24.0 + 30.0 + rows.len().max(1) as f32 * 20.0 + 16.0 + wr.detail.len() as f32 * 17.0 + 16.0 + 18.0 + 28.0;
    let mut back = out.batch();
    back.rect(px, py, pw, ph);
    out.fill(back, [0.04, 0.05, 0.10, 0.94]);
    let mut head = out.batch();
    head.text(px + 16.0, py + 14.0, 15.0, "WAR ROOM", 1.5);
    out.fill(head, with(acc, 0.98));
    let mut tx = px + 160.0;
    for (i, name) in crate::warroom::TABS.iter().enumerate() {
        let label = format!("{} {}", i + 1, name);
        let mut b = out.batch();
        b.text(tx, py + 16.0, if i == wr.tab { 13.0 } else { 11.0 }, &label, 1.0);
        out.fill(b, if i == wr.tab { with(acc, 0.98) } else { with(sec, 0.6) });
        tx += Batch::text_width(&label, 13.0) + 30.0;
    }
    let mut y = py + 54.0;
    for (text, tone, selected) in rows {
        if *selected {
            let mut hl = out.batch();
            hl.rect(px + 8.0, y - 3.0, pw - 16.0, 19.0);
            out.fill(hl, [1.0, 1.0, 1.0, 0.10]);
        }
        let c = match tone {
            1 => [0.45, 0.95, 0.55, 0.95],
            2 => [1.0, 0.50, 0.40, 0.95],
            3 => [0.62, 0.68, 0.78, 0.8],
            _ => [0.88, 0.93, 1.0, 0.95],
        };
        let mut b = out.batch();
        b.text(px + 18.0, y, 12.0, text, 1.0);
        out.fill(b, c);
        y += 20.0;
    }
    y += 14.0;
    for line in &wr.detail {
        let mut b = out.batch();
        b.text(px + 18.0, y, 10.0, line, 1.0);
        out.fill(b, [0.78, 0.86, 0.96, 0.85]);
        y += 17.0;
    }
    y += 14.0;
    let mut hint = out.batch();
    hint.text(px + 18.0, y, 10.0, &wr.hints, 1.0);
    out.fill(hint, with(sec, 0.65));
    if let Some(m) = &wr.message {
        let mut b = out.batch();
        b.text(px + 18.0, y + 22.0, 11.0, m, 1.0);
        out.fill(b, with(acc, 0.98));
    }
}
