//! The Test Range's panel: the weapons, and what they do to the dummy.

use super::*;

pub(super) fn test_range(out: &mut Canvas, f: &HudFrame) {
    let Some(p) = &f.range else { return };
    let (acc, sec) = (f.theme.accent(), f.theme.secondary());
    let [x, y, w, h] = p.rect;
    let mut back = out.batch();
    back.rect(x, y, w, h);
    out.fill(back, [0.05, 0.07, 0.14, 0.90]);
    let mut head = out.batch();
    head.text(x + 14.0, y + 14.0, 16.0, "TEST RANGE", 1.5);
    out.fill(head, with(acc, 0.98));
    let text = |out: &mut Canvas, at: [f32; 2], size: f32, t: &str, col: [f32; 4], max_w: f32| {
        let size = size.min(size * max_w / Batch::text_width(t, size).max(1.0));
        let mut b = out.batch();
        b.text(at[0], at[1], size, t, 1.0);
        out.fill(b, col);
    };
    for (label, info, at, on) in &p.guns {
        let room = w - 28.0 - 52.0 - 60.0;
        text(out, *at, 12.0, label, if *on { [0.9, 0.95, 1.0, 0.98] } else { [0.5, 0.54, 0.62, 0.9] }, room);
        text(out, [at[0], at[1] + 17.0], 10.0, info, if *on { [1.0, 0.82, 0.45, 0.95] } else { [0.45, 0.45, 0.45, 0.9] }, room);
    }
    for b in &p.buttons {
        garage::button(out, acc, b, 11.0);
    }
    for (t, at, big) in &p.lines {
        let col = if *big { with(acc, 1.0) } else { with(sec, 0.85) };
        text(out, *at, if *big { 17.0 } else { 11.0 }, t, col, w - 28.0);
    }
}
