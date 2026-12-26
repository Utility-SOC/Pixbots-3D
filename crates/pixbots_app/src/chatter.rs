//! Enemy chatter (the research report, item 19; Bungie: "if it isn't obvious, it's too subtle" — fewer than a third of players noticed AI
//! behaviour that was only shown, not said). When a wave starts, its squads say on the radio what the War Room has them doing: the first time
//! each tactic is used, and after that at most every `COOLDOWN` seconds. When the director is sure what you lean on, it says so, with a
//! (silly) counter, so the player hears the AI learning them.

use pixbots_director::Tactic;

/// Seconds of play between two lines (a first use of a tactic always speaks).
pub const COOLDOWN: f32 = 45.0;
/// How sure the director must be of your style (its share of your damage) before it remarks on it.
pub const NOTICE_SHARE: f64 = 0.45;

const TACTIC_LINES: [[&str; 3]; 3] = [
    ["STRAIGHT DOWN THE MIDDLE, SQUAD. IT WORKED LAST TIME.", "ALL TOGETHER NOW. NOBODY WANDER OFF.", "ONE BIG PUSH. THEY CAN'T SHOOT ALL OF US."],
    [
        "SPLIT UP! LEFT TEAM, RIGHT TEAM. THEY NEVER WATCH BOTH SIDES.",
        "PINCER! I'LL WAVE, YOU SNEAK ROUND.",
        "TWO SIDES AT ONCE. THEY ALWAYS TURN THE WRONG WAY.",
    ],
    ["HOLD... HOLD... EVERYONE HITS AT ONCE, ON MY MARK.", "SYNCHRONISE WATCHES. NOBODY GOES EARLY.", "RING THEM. WAIT FOR IT. WAIT FOR IT..."],
];

/// What the director says it has noticed, by style (`pixbots_director::style_name` order).
const NOTICED: [&str; 10] = [
    "THEY JUST SHOOT A LOT. SO DO WE.",
    "THEY LOVE FIRE. EVERYBODY BRING A BUCKET.",
    "ICE AGAIN? WRAP UP WARM, LADS.",
    "LIGHTNING FAN. SPREAD OUT AND DON'T HOLD HANDS.",
    "MIND THE WHIRLPOOLS. KEEP YOUR FEET ON THE TABLE.",
    "POISON. WHATEVER YOU DO, DON'T LICK ANYTHING.",
    "BIG BANGS INCOMING. NOBODY STAND NEXT TO ANYBODY.",
    "PLAIN OLD BULLETS. BOLT ON THE THICK PLATES.",
    "THEY SHOOT THROUGH SHIELDS. DON'T HIDE BEHIND ONE.",
    "THEY HEAL OFF US. MAKE IT QUICK.",
];

/// A role scores at least this (100 is a typical result) on enough trials before the radio says it is being sent because it works.
pub const PROVEN_SCORE: f32 = 180.0;
pub const PROVEN_TRIALS: u32 = 3;

#[derive(Clone, Debug, Default)]
pub struct Chatter {
    used: [bool; 3],
    since: f32,
    noticed: Option<usize>,
    said: u32,
    /// Roles already announced as working on you (once each per session).
    proven: Vec<String>,
}

/// What the radio says when it sends a role that has worked on you: the composition learning, out loud.
fn proven_line(role: &str, times: f32) -> String {
    let what = match role {
        "pyro" => "THE PYROS COOKED THEM LAST TIME. SEND THE PYROS.",
        "ranger" => "THEY CAN'T CATCH THE RANGERS. MORE RANGERS.",
        "assassin" => "THE ASSASSINS GOT THROUGH. DO THAT AGAIN.",
        "warden" => "THEY BOUNCE OFF THE WARDENS. WARDENS UP FRONT.",
        "gunner" => "THE GUNNERS WORE THEM DOWN. KEEP THE GUNNERS COMING.",
        _ => "THAT LOT HURT THEM LAST TIME. SAME AGAIN.",
    };
    format!("ENEMY RADIO: {what}  ({times:.1}X AS HARD ON YOU AS USUAL)")
}

impl Chatter {
    pub fn frame(&mut self, dt: f32) {
        self.since += dt;
    }

    /// A wave sends a role that has proven itself against you (its pool score, 100 typical, and trials): say so the first time, ahead of
    /// anything else (it is the learning players most need to hear about: what you face is chosen because of how you fight).
    pub fn proven_role(&mut self, role: &str, score: f32, trials: u32) -> Option<String> {
        if score < PROVEN_SCORE || trials < PROVEN_TRIALS || self.proven.iter().any(|r| r == role) {
            return None;
        }
        self.proven.push(role.to_string());
        self.since = 0.0;
        self.said += 1;
        Some(proven_line(role, score / 100.0))
    }

    /// A wave starts with these tactics, and the director's read on you (style, share): the line to say, if any.
    pub fn wave_start(&mut self, wave: u32, tactics: &[Tactic], top: Option<(usize, f64)>) -> Option<String> {
        // what it has noticed about you comes first, when it changes (and never on the first waves: it has to have watched you)
        if let Some((k, share)) = top.filter(|(_, s)| *s >= NOTICE_SHARE && wave >= 4) {
            if self.noticed != Some(k) && k < NOTICED.len() {
                self.noticed = Some(k);
                self.since = 0.0;
                self.said += 1;
                return Some(format!("ENEMY RADIO: {}  ({:.0}% OF YOUR DAMAGE)", NOTICED[k], share * 100.0));
            }
        }
        let fresh = tactics.iter().find(|t| !self.used[**t as usize]);
        let t = match fresh {
            Some(t) => *t,
            None if self.since >= COOLDOWN => *tactics.iter().max_by_key(|t| **t as u8)?,
            None => return None,
        };
        self.used[t as usize] = true;
        self.since = 0.0;
        self.said += 1;
        let lines = &TACTIC_LINES[t as usize];
        Some(format!("ENEMY RADIO: {}", lines[(self.said as usize + wave as usize) % lines.len()]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_new_tactic_always_speaks_then_the_radio_waits_its_turn() {
        let mut c = Chatter::default();
        assert!(c.wave_start(1, &[Tactic::Swarm], None).is_some(), "the first swarm is announced");
        assert!(c.wave_start(2, &[Tactic::Swarm], None).is_none(), "not again straight away");
        assert!(c.wave_start(3, &[Tactic::Pincer], None).unwrap().contains("RADIO"), "a new tactic speaks at once");
        c.frame(COOLDOWN + 1.0);
        assert!(c.wave_start(4, &[Tactic::Swarm], None).is_some(), "after the cooldown it may speak again");
    }

    #[test]
    fn a_role_that_works_on_you_is_announced_once() {
        let mut c = Chatter::default();
        assert!(c.proven_role("pyro", 150.0, 9).is_none(), "not proven enough");
        assert!(c.proven_role("pyro", 300.0, 2).is_none(), "too few trials");
        let l = c.proven_role("pyro", 300.0, 5).unwrap();
        assert!(l.contains("PYROS") && l.contains("3.0X"), "{l}");
        assert!(c.proven_role("pyro", 400.0, 9).is_none(), "once a session");
        assert!(c.proven_role("ranger", 200.0, 4).unwrap().contains("RANGERS"));
    }

    #[test]
    fn it_says_what_it_has_noticed_once_it_is_sure() {
        let mut c = Chatter::default();
        assert!(c.wave_start(2, &[], Some((1, 0.9))).is_none(), "too early to judge");
        let l = c.wave_start(5, &[], Some((1, 0.6))).unwrap();
        assert!(l.contains("FIRE") && l.contains("60%"), "{l}");
        assert!(c.wave_start(6, &[], Some((1, 0.7))).is_none(), "said once until it changes");
        assert!(c.wave_start(7, &[], Some((2, 0.3))).is_none(), "not sure enough");
    }
}
