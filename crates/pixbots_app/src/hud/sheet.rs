//! The garage's sheets: the bots, and the question before tiles in use are given up.

use super::*;

pub(super) fn sheet(out: &mut Canvas, f: &HudFrame) {
    let Some(s) = &f.sheet else { return };
    let (acc, sec) = (f.theme.accent(), f.theme.secondary());
    let [x, y, w, h] = s.rect;
    let mut veil = out.batch();
    veil.rect(0.0, 0.0, out.w, out.h);
    out.fill(veil, [0.02, 0.03, 0.06, 0.55]);
    let mut back = out.batch();
    back.rect(x, y, w, h);
    out.fill(back, [0.05, 0.07, 0.13, 0.99]);
    let mut head = out.batch();
    head.text(x + 20.0, y + 14.0, 17.0, &s.title, 1.5);
    out.fill(head, with(acc, 0.98));
    for (t, at, size, bright) in &s.texts {
        let room = x + w - 20.0 - at[0];
        let size = size.min(size * room / Batch::text_width(t, *size).max(1.0));
        let mut b = out.batch();
        b.text(at[0], at[1], size, t, 1.0);
        out.fill(b, if *bright { [0.94, 0.96, 1.0, 0.98] } else { with(sec, 0.9) });
    }
    for b in &s.buttons {
        garage::button(out, acc, b, 11.0);
    }
}
