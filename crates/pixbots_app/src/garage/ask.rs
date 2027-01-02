//! Giving tiles or a part up for good (the owner, 2027-01-01): one question for the whole action, with a list of what the other bots would really lose and
//! which bots. Nothing is asked when nobody would miss anything. Every way of giving something up comes through here.

use super::bots::Loss;
use super::sheet::{self, Act, Sheet};
use super::Session;
use pixbots_build::model::Part;
use pixbots_build::Build;
use pixbots_sim::{Haul, LootTile};

/// What is about to be given up.
#[derive(Clone, Debug, PartialEq)]
pub enum What {
    /// Tiles out of the haul, for scrap.
    Scrap(Vec<(LootTile, u32)>),
    /// Tiles put up before a tournament (the app does it).
    Stake(Vec<LootTile>),
    /// Row `row` of the parts list, a part that these bots wear (the app does it).
    Part { row: usize, bots: Vec<String>, name: String },
}

#[derive(Clone, Debug, PartialEq)]
pub struct Ask {
    pub what: What,
    pub losses: Vec<Loss>,
}

impl Ask {
    pub fn sheet(&self, window: (f32, f32), cursor: [f32; 2]) -> Sheet {
        let count = |n: u32| format!("{n} TILE{}", if n == 1 { "" } else { "S" });
        match &self.what {
            What::Scrap(give) => {
                let n: u32 = give.iter().map(|g| g.1).sum();
                let kept: u32 = self.losses.iter().map(|l| l.n).sum();
                sheet::question(
                    &format!("SCRAP {}? A BOT WITHOUT ONE OF THESE HAS AN EMPTY HEX", count(n)),
                    &sheet::lines(&self.losses),
                    kept < n,
                    window,
                    cursor,
                )
            }
            What::Stake(t) => {
                let text = format!("PUT UP {}? BELOW THE FIRST FOUR THEY ARE GONE", count(t.len() as u32));
                sheet::question(&text, &sheet::lines(&self.losses), false, window, cursor)
            }
            What::Part { bots, name, .. } => {
                let line = format!("{}: {}", name.to_uppercase(), bots.join(", "));
                sheet::question("SELL THIS PART? THEY WEAR A PLAIN ONE INSTEAD", &[line], false, window, cursor)
            }
        }
    }
}

impl Session {
    /// Scrap these tiles out of the haul, or ask first.
    pub fn give_up(&mut self, give: Vec<(LootTile, u32)>, haul: &mut Haul) {
        let losses = self.losses(&give, haul);
        if losses.is_empty() {
            return self.scrap(&give, haul);
        }
        self.ask = Some(Ask { what: What::Scrap(give), losses });
    }

    fn scrap(&mut self, give: &[(LootTile, u32)], haul: &mut Haul) {
        let (mut n, mut gained) = (0, 0);
        for (t, count) in give {
            for _ in 0..*count {
                if let Some(v) = haul.sell_one(t) {
                    (n, gained) = (n + 1, gained + v);
                }
            }
        }
        self.inv_sel = self.inv_sel.min(self.view(haul).len().saturating_sub(1));
        let what = match give {
            [(t, 1)] => format!("a {}", crate::stakes::name(t).to_lowercase()),
            _ => format!("{n} tile{}", if n == 1 { "" } else { "s" }),
        };
        self.say(format!("sold {what} for {gained} scrap ({} in all)", haul.scrap));
    }

    /// Answer the question. What is left for the app to do comes back: a stake or a part that was agreed to.
    pub fn answer(&mut self, a: Act, haul: &mut Haul) -> Option<What> {
        let ask = self.ask.take()?;
        match (a, ask.what) {
            (Act::All, What::Scrap(give)) => self.scrap(&give, haul),
            (Act::Rest, What::Scrap(mut give)) => {
                for (t, n) in give.iter_mut() {
                    *n -= ask.losses.iter().find(|l| l.tile == *t).map_or(0, |l| l.n.min(*n));
                }
                give.retain(|g| g.1 > 0);
                self.scrap(&give, haul);
            }
            (Act::All, what) => return Some(what),
            _ => self.say("kept: nothing was given up"),
        }
        None
    }

    /// `part` is sold: the other bots that wear it get the plain one of the same slot, with what it has room for left in the collection.
    pub fn part_sold(&mut self, part: &Part, plain: &Build) {
        self.forget_part(part);
        self.take_off_others(part, plain);
    }
}
