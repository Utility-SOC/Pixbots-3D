//! The championships in the game (`docs/CHAMPIONSHIPS.md`): drives the pure bracket of `pixbots_tournament` from the frame loop. A tournament comes after every 25th wave
//! and does not advance the wave number. The shop board shows the bracket; Enter plays the player's next match, which is a wave against one named character, ended
//! by a kill (the sim's match mode). Prizes go into the haul; the champion kit is a trophy (the kits themselves are P3.10).

use crate::enemies::Roster;
use pixbots_build::BodySlot;
use pixbots_director::{SquadPlan, Tactic, WavePlan};
use pixbots_sim::{ComponentDrop, EnemyTemplate, LootDrop, LootTile};
use pixbots_tournament::{award_for, info, roster_for, Award, Fill, Prize, Round, Slot, Tournament, TournamentInfo, BRANDS};

/// What a character fights with: one of the five roles of the enemy roster (the cast's looks and G's archetypes decide which).
pub fn role_of(id: &str) -> &'static str {
    match id {
        "luna" | "zane" | "jin" | "rex" | "silas" | "influencer" | "evan" => "assassin",
        "arthur" | "sammy" | "grog" | "cosplayer" | "tiny_kid" | "dan" => "gunner",
        "declan" | "rudy" | "professor_p" | "band_kid" | "hrothgar" => "pyro",
        "leo" | "beatrice" | "maya" | "joe" => "ranger",
        _ => "warden", // vance, chloe, coach, hall monitor, frank
    }
}

/// How much tougher and harder-hitting a named character's bot is than a regular one: "a little h4x" (1.0 + half their skill, so Arthur is 1.5 and the Grand five
/// about 1.45).
pub fn h4x(skill: f32) -> f32 {
    1.0 + 0.5 * skill.clamp(0.0, 1.0)
}

/// The slots of a design, all of them (a named bot's every component is of the league's rarity).
pub const ALL_SLOTS: [BodySlot; 7] = [BodySlot::Torso, BodySlot::Head, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Backpack];

/// A named character's bot for the league: their role's design with every component and tile at the league's rarity, made `h4x` tougher and stronger.
pub fn match_bot(roster: &Roster, id: &str, league_rarity: u8, wave: u32, packets: bool) -> Option<(pixbots_build::Build, EnemyTemplate, &'static str)> {
    let role = role_of(id);
    let base = roster.designs.iter().position(|(n, _)| *n == role)?;
    let skill = pixbots_tournament::roster::ALL.iter().find(|c| c.id == id).map_or(0.5, |c| c.skill);
    let _ = (wave, packets);
    let (b, mut t) = roster.graded_template(base, &ALL_SLOTS, league_rarity)?;
    let k = h4x(skill);
    for c in t.spec.cubes.iter_mut() {
        c.hp *= k;
    }
    for m in t.mounts.iter_mut() {
        m.damage *= k;
    }
    Some((b, t, role))
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// The board is up: Enter plays the next round.
    Board,
    /// The player's match is being fought.
    InMatch,
    /// It is over: the final order and the prizes are up; Enter takes them.
    Results,
}

/// One tournament in progress.
pub struct Run {
    pub t: Tournament,
    pub stage: Stage,
    pub round: Option<Round>,
    /// The entry index of the opponent in the match being fought.
    pub opponent: Option<usize>,
    /// What the last round decided, one line each (winner beat loser).
    pub last: Vec<String>,
    pub info: TournamentInfo,
}

/// What `advance` asks the game to do.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Step {
    /// Fight the player's match against this entry.
    Fight { opponent: usize },
    /// The round was played without the player (a bye, or they are out); the board has changed.
    Played,
    /// The tournament is over.
    Over,
}

impl Run {
    /// A tournament after `wave`, seeded from the last result (`previous`: ids, best first; empty for the first).
    pub fn start(wave: u32, run_seed: u64, previous: &[String], player_skill: f32) -> Option<Run> {
        let info = pixbots_tournament::tournament_after_wave(wave)?;
        let t = Tournament::new(info, &roster_for(info.grand), player_skill, if previous.is_empty() { None } else { Some(previous) }, run_seed);
        Some(Run { t, stage: Stage::Board, round: None, opponent: None, last: Vec::new(), info })
    }

    pub fn player_out(&self) -> bool {
        !self.t.entries[self.t.player()].alive()
    }

    /// Enter on the board: plan the next round and say what happens.
    pub fn advance(&mut self) -> Step {
        let Some(round) = self.t.plan_round() else {
            self.stage = Stage::Results;
            return Step::Over;
        };
        if let Some(m) = round.players_match(&self.t) {
            let p = self.t.player();
            let opp = if m.a == p { m.b } else { m.a };
            self.opponent = Some(opp);
            self.round = Some(round);
            self.stage = Stage::InMatch;
            return Step::Fight { opponent: opp };
        }
        self.record(&round, None);
        Step::Played
    }

    /// The player's match ended: `won` is the sim's result.
    pub fn match_over(&mut self, won: bool) {
        let (Some(round), Some(opp)) = (self.round.take(), self.opponent.take()) else { return };
        let winner = if won { self.t.player() } else { opp };
        self.record(&round, Some(winner));
    }

    fn record(&mut self, round: &Round, players_winner: Option<usize>) {
        let results = self.t.finish_round(round, players_winner);
        self.last = results.iter().map(|(w, l)| format!("{} BEAT {}", self.t.entries[*w].name.to_uppercase(), self.t.entries[*l].name.to_uppercase())).collect();
        self.stage = if self.t.finished() { Stage::Results } else { Stage::Board };
        if self.stage == Stage::Board && self.player_out() {
            // the player is out: the rest of the tournament is played without them, at once
            while let Some(r) = self.t.plan_round() {
                self.t.finish_round(&r, None);
            }
            self.stage = Stage::Results;
        }
    }

    /// The player's final place (1 is the champion) and their prize.
    pub fn players_award(&self) -> (usize, Award) {
        let places = self.t.placements();
        let p = self.t.player();
        let place = places.iter().position(|i| *i == p).map_or(places.len(), |i| i + 1);
        let e = &self.t.entries[p];
        (place, award_for(&self.info, place, e.wins_below > 0, e.lost_every_match()))
    }
}

/// The loot a prize turns into. A component comes as a part of the league's rarity built by the sponsor (its maker is carried in the seed), with loose tiles in the
/// haul standing for the hexes it comes with (empty none, partial the least that makes it work, full a well built set: until the kits and prefilled parts of P3.10
/// exist). The champion kit is not loot: it is returned as the trophy line.
pub fn award_loot(a: &Award, info: &TournamentInfo, seed: u32) -> (Vec<LootDrop>, Option<String>) {
    let mut out: Vec<LootDrop> = Vec::new();
    let mut trophy = None;
    let brand = BRANDS.iter().position(|b| *b == info.sponsor).unwrap_or(0) as u32;
    let comp = |slot: u8, n: u32| ComponentDrop { slot, rarity: info.rarity, seed: (brand << 16) | ((seed.wrapping_add(n)) & 0xffff), prefix: "Prize" };
    // loose tiles that stand for a component's hexes: a few cheap plumbing pieces (partial) or a full set (full), at the league's rarity
    const BASIC: [&str; 4] = ["Amplifier", "Reflector", "Splitter", "Weapon Mount"];
    const BLING: [&str; 8] = ["Amplifier", "Amplifier", "Reflector", "Splitter", "Shield Generator", "Accumulator", "Elemental Infuser", "Weapon Mount"];
    let fill = |f: Fill, out: &mut Vec<LootDrop>| {
        let list: &[&str] = match f {
            Fill::Empty => &[],
            Fill::Partial => &BASIC[..3],
            Fill::Full => &BLING,
        };
        for t in list {
            out.push(LootDrop::Tile(LootTile::new(t, info.rarity)));
        }
    };
    match a.prize {
        Prize::ChampionKit { sponsor, rarity } => trophy = Some(format!("CHAMPION KIT: {} {}", sponsor.to_uppercase(), ["COMMON", "UNCOMMON", "RARE", "LEGENDARY", "MYTHIC"][rarity.min(4) as usize])),
        Prize::Component { slot, fill: f, .. } => {
            let (n, slots): (u32, &[u8]) = match slot {
                Slot::Backpack => (0, &[7]),
                Slot::Arm => (1, &[1, 2]),
                Slot::Leg => (2, &[3, 4]),
                Slot::Head => (3, &[5]),
            };
            out.push(LootDrop::Component(comp(slots[(seed as usize) % slots.len()], n)));
            fill(f, &mut out);
        }
        Prize::TilesOnly | Prize::Nothing => {}
    }
    if let Some((tile, rarity)) = a.signature {
        out.push(LootDrop::Tile(LootTile::new(tile, rarity)));
    }
    if let Some(t) = a.tiles {
        // hex tiles of the earned rarity: a rotation through the useful plumbing, so a run's prizes are the same each time
        const POOL: [&str; 6] = ["Amplifier", "Reflector", "Splitter", "Shield Generator", "Accumulator", "Weapon Mount"];
        for k in 0..t.count as usize {
            out.push(LootDrop::Tile(LootTile::new(POOL[(seed as usize + k) % POOL.len()], t.rarity)));
        }
    }
    (out, trophy)
}

/// Whether the player's bot is locked for the whole tournament: on the spicy and upper difficulties (Hard, Why Are You Doing This To Yourself).
pub fn bot_locked(d: pixbots_sim::Difficulty) -> bool {
    use pixbots_sim::Difficulty::*;
    matches!(d, SpicyMedium | Hard | SpicyHard | WhyAreYou)
}

/// The plan for one match: a single named bot (template `k` of the roster) a little way off.
pub fn match_plan(wave: u32, k: u16) -> WavePlan {
    WavePlan { wave, squads: vec![SquadPlan { template: k, count: 1, tactic: Tactic::Swarm, bearing: std::f32::consts::PI * 0.5, spread: 4.0, per_bot: Vec::new() }] }
}

/// The text of the shop board: three columns (winners', losers', loser-loser) of the names still in, and the last round's results.
pub fn board_text(run: &Run) -> crate::hud::TournamentBoard {
    let p = run.t.player();
    let opp = run.opponent;
    let mut columns: Vec<(String, Vec<(String, u8)>)> = vec![("WINNERS".to_string(), Vec::new()), ("LOSERS".to_string(), Vec::new()), ("LOSER-LOSER".to_string(), Vec::new())];
    let mut order: Vec<usize> = (0..run.t.entries.len()).filter(|i| run.t.entries[*i].alive()).collect();
    order.sort_by_key(|i| run.t.entries[*i].seed);
    for i in order {
        let e = &run.t.entries[i];
        let mark = if i == p { 2 } else if Some(i) == opp { 1 } else { 0 };
        columns[e.bracket as usize].1.push((format!("{}{}", e.name.to_uppercase(), if e.losses > 0 { format!(" ({})", e.losses) } else { String::new() }), mark));
    }
    let alive = run.t.entries.iter().filter(|e| e.alive()).count();
    let out: Vec<String> = { let mut o: Vec<&crate::tournament::Entry> = run.t.entries.iter().filter(|e| !e.alive()).collect(); o.sort_by_key(|e| std::cmp::Reverse(e.out_order)); o.iter().map(|e| e.name.to_uppercase()).collect() };
    let footer = match run.stage {
        Stage::Board if run.player_out() => "YOU ARE OUT   ENTER: SEE THE RESULT".to_string(),
        Stage::Board => "ENTER: NEXT ROUND".to_string(),
        Stage::InMatch => "THE MATCH IS ON".to_string(),
        Stage::Results => "ENTER: TAKE YOUR PRIZE".to_string(),
    };
    crate::hud::TournamentBoard {
        title: format!("{}   SPONSORED BY {}   ROUND {}   {} STILL IN", pixbots_tournament::schedule::league_name(&run.info), run.info.sponsor.to_uppercase(), run.t.round, alive),
        columns,
        out,
        last: run.last.clone(),
        footer,
    }
}

pub use pixbots_tournament::Entry;
pub fn _info(n: u32) -> TournamentInfo {
    info(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    use pixbots_tournament::roster::ALL;

    #[test]
    fn every_character_fights_with_a_role_of_the_roster() {
        for c in ALL.iter() {
            assert!(crate::enemies::NAMES.contains(&role_of(c.id)), "{}", c.id);
        }
        assert!(h4x(1.0) > h4x(0.3) && h4x(0.0) == 1.0 && h4x(0.9) < 1.5);
    }

    #[test]
    fn a_tournament_runs_from_the_board_to_the_results_whoever_wins() {
        for player_wins in [true, false] {
            let mut run = Run::start(25, 4, &[], 0.5).expect("wave 25 has a tournament");
            let mut guard = 0;
            loop {
                match run.advance() {
                    Step::Fight { opponent } => {
                        assert_ne!(opponent, run.t.player());
                        run.match_over(player_wins);
                    }
                    Step::Played => {}
                    Step::Over => break,
                }
                if run.stage == Stage::Results {
                    break;
                }
                guard += 1;
                assert!(guard < 300, "it must end");
            }
            let (place, award) = run.players_award();
            if player_wins {
                assert_eq!(place, 1, "a player who wins every match is the champion");
                assert!(matches!(award.prize, Prize::ChampionKit { sponsor: "farsight", rarity: 0 }), "{award:?}");
            } else {
                assert_eq!(award.prize, Prize::Nothing, "a player who loses every match they play gets nothing");
            }
            assert!(run.t.finished());
        }
    }

    #[test]
    fn a_prize_becomes_loot_and_the_champion_kit_becomes_a_trophy() {
        let i = info(2); // Uncommon, Aegis
        let (loot, trophy) = award_loot(&award_for(&i, 1, false, false), &i, 7);
        assert!(trophy.is_some_and(|t| t.contains("AEGIS") && t.contains("UNCOMMON")));
        assert!(loot.iter().any(|d| matches!(d, LootDrop::Tile(t) if t.tile_type == "Shield Generator")), "the sponsor's signature tile");
        let (loot, trophy) = award_loot(&award_for(&i, 2, false, false), &i, 7);
        assert!(trophy.is_none());
        let comps: Vec<&ComponentDrop> = loot.iter().filter_map(|d| if let LootDrop::Component(c) = d { Some(c) } else { None }).collect();
        assert_eq!((comps.len(), comps[0].slot, comps[0].rarity), (1, 7, 1), "a backpack of the league's rarity");
        assert_eq!(comps[0].maker(), 1, "built by the sponsor (Aegis is the second brand)");
        let tiles = |place| award_loot(&award_for(&i, place, false, false), &i, 7).0.iter().filter(|d| matches!(d, LootDrop::Tile(_))).count();
        assert!(tiles(2) > tiles(3) && tiles(3) > tiles(4), "a full backpack comes with more tiles than a partial one, and an empty one with none of its own");
        let (below, _) = award_loot(&award_for(&i, 20, false, false), &i, 7);
        assert!(!below.iter().any(|d| matches!(d, LootDrop::Component(_))), "below 13th, no components");
        assert!(award_loot(&award_for(&i, 20, false, true), &i, 7).0.is_empty(), "nothing at all for whoever lost every match");
    }

    #[test]
    fn the_bot_is_locked_on_the_spicy_and_upper_difficulties_only() {
        use pixbots_sim::Difficulty::*;
        assert!(!bot_locked(Easy) && !bot_locked(Medium));
        assert!(bot_locked(SpicyMedium) && bot_locked(Hard) && bot_locked(SpicyHard) && bot_locked(WhyAreYou));
    }

    #[test]
    fn named_bots_are_the_leagues_rarity_and_h4x() {
        let roster = Roster::load(0, true, 1, true);
        if roster.templates.is_empty() {
            return; // the designs are read from config/enemies relative to the working directory
        }
        let (b, t, role) = match_bot(&roster, "arthur", 3, 75, true).unwrap();
        assert_eq!(role, "gunner");
        assert!(b.parts.iter().all(|p| p.rarity == 3), "every component is Legendary in a Legendary league");
        let (_, plain, _) = match_bot(&roster, "sammy", 3, 75, true).unwrap();
        let hp = |t: &EnemyTemplate| t.spec.cubes.iter().map(|c| c.hp).sum::<f32>();
        assert!(hp(&t) > hp(&plain), "Arthur is tougher than Sammy of the same design");
    }
}
