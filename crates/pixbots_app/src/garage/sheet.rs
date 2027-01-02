//! The garage's two sheets over the workbench: the bots, and the one question before tiles or a part that other bots use are given up. Laid out here,
//! drawn by the HUD; no GL, so what fits and what a click does are tested.

use super::bots::{Loss, PLACES};
use crate::flat::FlatBtn;
use pixbots_build::displacement;
use pixbots_sim::loot::RARITY_NAMES;

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Act {
    Use(usize),
    Name(usize),
    Copy(usize),
    Small(usize),
    Empty(usize),
    Close,
    /// The question: give everything up, only what no other bot misses, or nothing.
    All,
    Rest,
    Cancel,
}

#[derive(Clone, Debug, Default)]
pub struct Sheet {
    pub rect: [f32; 4],
    pub title: String,
    /// A line: the text, where, how tall, and whether it is bright.
    pub texts: Vec<(String, [f32; 2], f32, bool)>,
    pub buttons: Vec<FlatBtn>,
    pub hits: Vec<([f32; 4], Act)>,
}

/// A place for a bot, as the sheet shows it.
#[derive(Clone, Debug, Default)]
pub struct Place {
    pub name: String,
    pub on_bench: bool,
    /// None: nothing is built there.
    pub size: Option<u32>,
    /// Its name is being typed.
    pub naming: bool,
    /// EMPTY was pressed once.
    pub sure: bool,
}

/// The next tournament: after which wave, its league, and the biggest bot it takes.
#[derive(Clone, Debug, Default)]
pub struct Next {
    pub wave: u32,
    pub league: String,
    pub most: u32,
}

impl Sheet {
    fn new(title: &str, (w, h): (f32, f32), size: [f32; 2]) -> Sheet {
        let (sw, sh) = (size[0].min(w - 16.0), size[1].min(h - 16.0));
        Sheet { rect: [((w - sw) * 0.5).floor(), ((h - sh) * 0.5).floor(), sw, sh], title: title.to_string(), ..Default::default() }
    }

    fn button(&mut self, x: f32, y: f32, label: &str, on: bool, act: Act, cursor: [f32; 2]) -> f32 {
        let w = crate::hud::Batch::text_width(label, 11.0) + 24.0;
        let r = [x, y, w, 30.0];
        let hover = cursor[0] >= r[0] && cursor[0] <= r[0] + r[2] && cursor[1] >= r[1] && cursor[1] <= r[1] + r[3];
        self.buttons.push(FlatBtn { label: label.to_string(), rect: r, on, hover });
        self.hits.push((r, act));
        x + w + 8.0
    }
}

/// Which leagues a bot of this size may enter, in words.
pub fn leagues(size: u32) -> String {
    match (0..5u8).find(|r| size <= displacement::budget(*r)) {
        Some(0) => "FITS EVERY LEAGUE".to_string(),
        Some(4) => "FITS MYTHIC LEAGUES ONLY".to_string(),
        Some(r) => format!("FITS {} LEAGUES AND UP", RARITY_NAMES[r as usize].to_uppercase()),
        None => "TOO BIG FOR EVERY LEAGUE".to_string(),
    }
}

/// "612 OF 640: FITS".
pub fn against(size: u32, most: u32) -> String {
    format!("{size} OF {most}: {}", if size <= most { "FITS" } else { "TOO BIG" })
}

pub fn bots(places: &[Place; PLACES], next: Option<&Next>, window: (f32, f32), cursor: [f32; 2]) -> Sheet {
    const ROW: f32 = 112.0;
    let mut s = Sheet::new("YOUR BOTS", window, [720.0, 132.0 + ROW * PLACES as f32]);
    let [x, y, ..] = s.rect;
    s.texts.push(("THEY SHARE YOUR TILES AND PARTS: ONE TILE CAN BE IN ALL OF THEM AT ONCE".into(), [x + 20.0, y + 42.0], 11.0, false));
    for (i, p) in places.iter().enumerate() {
        let (tx, ty) = (x + 20.0, y + 72.0 + i as f32 * ROW);
        let name = if p.naming { format!("{}_", p.name) } else { p.name.clone() };
        let Some(size) = p.size else {
            s.texts.push((format!("{}  EMPTY", i + 1), [tx, ty], 15.0, false));
            let bx = s.button(tx, ty + 56.0, "COPY THE BOT ON THE BENCH", false, Act::Copy(i), cursor);
            s.button(bx, ty + 56.0, "A SMALL BOT FOR TOURNAMENTS", false, Act::Small(i), cursor);
            continue;
        };
        s.texts.push((format!("{}  {name}{}", i + 1, if p.on_bench { "   ON THE BENCH" } else { "" }), [tx, ty], 15.0, true));
        let now = next.map_or(String::new(), |n| format!("NEXT TOURNAMENT, AFTER WAVE {} ({}): {}", n.wave, n.league.to_uppercase(), against(size, n.most)));
        s.texts.push((now, [tx, ty + 22.0], 11.0, next.is_some_and(|n| size <= n.most)));
        s.texts.push((format!("SIZE {size}   {}", leagues(size)), [tx, ty + 39.0], 10.0, false));
        let mut bx = tx;
        if !p.on_bench {
            bx = s.button(bx, ty + 56.0, "PUT IT ON THE BENCH", true, Act::Use(i), cursor);
        }
        bx = s.button(bx, ty + 56.0, if p.naming { "DONE (ENTER)" } else { "RENAME" }, p.naming, Act::Name(i), cursor);
        if !p.on_bench {
            s.button(bx, ty + 56.0, if p.sure { "PRESS AGAIN: TAKE IT APART" } else { "TAKE IT APART" }, p.sure, Act::Empty(i), cursor);
        }
    }
    let foot = y + s.rect[3] - 42.0;
    s.button(x + 20.0, foot, "BACK (ESC)", false, Act::Close, cursor);
    s
}

/// The question's lines: each tile, how many, and who uses it.
pub fn lines(losses: &[Loss]) -> Vec<String> {
    losses.iter().map(|l| format!("{} {}: {}", l.n, crate::stakes::name(&l.tile), l.bots.join(", "))).collect()
}

/// The one question. `rest`: giving up only what nobody misses is a choice.
pub fn question(what: &str, lines: &[String], rest: bool, window: (f32, f32), cursor: [f32; 2]) -> Sheet {
    const LINE: f32 = 18.0;
    let room = (((window.1 - 16.0 - 150.0) / LINE).floor().max(2.0) as usize).min(22);
    let shown = if lines.len() > room { room - 1 } else { lines.len() };
    let rows = shown + usize::from(lines.len() > shown);
    let mut s = Sheet::new("YOUR OTHER BOTS USE THESE", window, [640.0, 142.0 + rows as f32 * LINE]);
    let [x, y, _, h] = s.rect;
    s.texts.push((what.to_string(), [x + 20.0, y + 44.0], 11.0, false));
    for (k, l) in lines.iter().take(shown).enumerate() {
        s.texts.push((l.clone(), [x + 20.0, y + 70.0 + k as f32 * LINE], 12.0, true));
    }
    if lines.len() > shown {
        s.texts.push((format!("AND {} MORE KINDS", lines.len() - shown), [x + 20.0, y + 70.0 + shown as f32 * LINE], 12.0, false));
    }
    let foot = y + h - 46.0;
    let mut bx = s.button(x + 20.0, foot, "GO AHEAD", false, Act::All, cursor);
    if rest {
        bx = s.button(bx, foot, "KEEP THOSE, GIVE UP THE REST", true, Act::Rest, cursor);
    }
    s.button(bx, foot, "CANCEL (ESC)", !rest, Act::Cancel, cursor);
    s
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::Batch;
    use pixbots_sim::LootTile;

    fn fits(s: &Sheet, (w, h): (f32, f32)) {
        let [x, y, sw, sh] = s.rect;
        assert!(x >= 0.0 && y >= 0.0 && x + sw <= w && y + sh <= h);
        for (i, b) in s.buttons.iter().enumerate() {
            let [bx, by, bw, bh] = b.rect;
            assert!(bx >= x && bx + bw <= x + sw && by >= y && by + bh <= y + sh, "{} in {w}x{h}", b.label);
            for o in &s.buttons[i + 1..] {
                assert!(
                    by + bh <= o.rect[1] || o.rect[1] + o.rect[3] <= by || bx + bw <= o.rect[0] || o.rect[0] + o.rect[2] <= bx,
                    "{} / {}",
                    b.label,
                    o.label
                );
            }
            for (t, at, size, _) in &s.texts {
                let clear = at[1] + size <= by || at[1] >= by + bh || at[0] >= bx + bw || at[0] + Batch::text_width(t, *size) <= bx;
                assert!(clear, "{t} / {}", b.label);
            }
        }
    }

    #[test]
    fn both_sheets_fit_the_window_and_every_button_is_its_own() {
        let place = |on_bench, size| Place { name: "WWWWWWWWWWWWWWWW".into(), on_bench, size, naming: true, sure: true };
        let next = Next { wave: 9975, league: "Mythic Grand Championship".into(), most: 1234 };
        let loss = Loss { tile: LootTile::new("Directional Conduit", 3), n: 12, bots: vec!["WWWWWWWWWWWWWWWW".into(); 2] };
        for window in [(1280.0, 720.0), (960.0, 720.0), (1700.0, 720.0)] {
            let s = bots(&[place(true, Some(9999)), place(false, Some(9999)), place(false, None)], Some(&next), window, [0.0; 2]);
            fits(&s, window);
            assert_eq!(s.hits.len(), 1 + 3 + 2 + 1);
            for n in [1, 4, 40, 300] {
                let l = lines(&vec![loss.clone(); n]);
                let s = question("SCRAP 30 TILES?", &l, true, window, [0.0; 2]);
                fits(&s, window);
                let told = s.texts.iter().filter(|t| t.0.contains("CONDUIT")).count();
                assert!(told == n || s.texts.last().unwrap().0 == format!("AND {} MORE KINDS", n - told));
                assert_eq!(s.hits.iter().map(|h| h.1).collect::<Vec<_>>(), [Act::All, Act::Rest, Act::Cancel]);
            }
        }
    }

    #[test]
    fn a_size_is_told_in_leagues() {
        let b = |r| displacement::budget(r);
        assert_eq!(leagues(b(0)), "FITS EVERY LEAGUE");
        assert_eq!(leagues(b(0) + 1), "FITS UNCOMMON LEAGUES AND UP");
        assert_eq!(leagues(b(4)), "FITS MYTHIC LEAGUES ONLY");
        assert_eq!(leagues(b(4) + 1), "TOO BIG FOR EVERY LEAGUE");
        assert_eq!(against(612, 640), "612 OF 640: FITS");
    }
}
