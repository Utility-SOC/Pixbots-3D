//! The bracket: triple elimination in three brackets (the user's design, `docs/CHAMPIONSHIPS.md`).
//!
//! Everyone starts in the winners' bracket. **A defeat is an elimination:** the first drops a competitor into the losers' bracket, the second into the loser-loser
//! bracket, the third is out. The losers' bracket cannot start before the first round of the winners' bracket has been played, and the loser-loser bracket not
//! before the losers' bracket has losers (both follow because a bracket plays whoever is in it). **The survivor of a lower bracket that nothing feeds any more climbs
//! back into the bracket above** (keeping its defeats). Each round pairs every bracket's members best seed against worst seed; an odd number leaves the best seed a
//! bye; when no bracket has two members left, the best two survivors meet. Matches the player is not in are decided by skill with a seeded roll, except that Arthur,
//! who is always maxed out, never loses to anyone but the player. The player's own match is a wave: the game plays it and reports who won.

use crate::roster::{Competitor, ARTHUR, PLAYER_ID};
use crate::schedule::TournamentInfo;
use crate::Rng;

/// Defeats that put a competitor out.
pub const ELIMINATIONS: u8 = 3;

#[derive(Clone, Debug, PartialEq)]
pub struct Entry {
    pub id: String,
    pub name: String,
    pub skill: f32,
    pub player: bool,
    /// 0 is the best seed.
    pub seed: usize,
    pub losses: u8,
    /// 0 winners', 1 losers', 2 loser-loser.
    pub bracket: u8,
    pub played: u32,
    pub wins: u32,
    /// Matches won while in the losers' or the loser-loser bracket.
    pub wins_below: u32,
    /// The round it went out in, and its order among those who went out (later is better).
    pub out_round: Option<u32>,
    pub out_order: Option<u32>,
}

impl Entry {
    pub fn alive(&self) -> bool {
        self.out_round.is_none()
    }
    /// Lost every match it played (and played at least one): it wins no prize at all.
    pub fn lost_every_match(&self) -> bool {
        self.played > 0 && self.wins == 0
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Pairing {
    pub a: usize,
    pub b: usize,
    /// The bracket it is played in (the better of the two when they come from different brackets in the final).
    pub bracket: u8,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Round {
    pub number: u32,
    pub pairings: Vec<Pairing>,
    pub byes: Vec<usize>,
}

impl Round {
    /// The player's pairing, if it has one this round.
    pub fn players_match(&self, t: &Tournament) -> Option<Pairing> {
        self.pairings.iter().copied().find(|p| t.entries[p.a].player || t.entries[p.b].player)
    }
}

#[derive(Clone, Debug)]
pub struct Tournament {
    pub info: TournamentInfo,
    pub entries: Vec<Entry>,
    pub round: u32,
    rng: Rng,
    out_counter: u32,
    done: bool,
}

impl Tournament {
    /// A tournament of `competitors` and the player (whose `skill` the game gives: how strong their bot is for the league).
    /// `previous` is the last tournament's final order of ids, best first: the winner is seeded first and so meets the lowest loser, and so on. With none (the
    /// first tournament) the seeding is random with Arthur on top. Newcomers (the player the first time, the Grand five) are seeded after those who were there.
    /// Arthur is always kept in the top half.
    pub fn new(info: TournamentInfo, competitors: &[Competitor], player_skill: f32, previous: Option<&[String]>, seed: u64) -> Tournament {
        let mut rng = Rng::new(seed ^ ((info.number as u64) << 32));
        let mut entries: Vec<Entry> = competitors
            .iter()
            .map(|c| Entry {
                id: c.id.to_string(),
                name: c.name.to_string(),
                skill: c.skill,
                player: false,
                seed: 0,
                losses: 0,
                bracket: 0,
                played: 0,
                wins: 0,
                wins_below: 0,
                out_round: None,
                out_order: None,
            })
            .collect();
        entries.push(Entry {
            id: PLAYER_ID.to_string(),
            name: "YOU".to_string(),
            skill: player_skill,
            player: true,
            seed: 0,
            losses: 0,
            bracket: 0,
            played: 0,
            wins: 0,
            wins_below: 0,
            out_round: None,
            out_order: None,
        });
        // the seed order
        let mut order: Vec<usize> = (0..entries.len()).collect();
        match previous {
            None => {
                // random, Arthur on top
                for i in (1..order.len()).rev() {
                    order.swap(i, rng.below(i + 1));
                }
                if let Some(p) = order.iter().position(|i| entries[*i].id == ARTHUR) {
                    let a = order.remove(p);
                    order.insert(0, a);
                }
            }
            Some(prev) => {
                let rank = |e: &Entry| prev.iter().position(|id| *id == e.id);
                // those who were there, in their last placement; then the newcomers, strongest first (ties by a roll, so the seeding is fair and replays)
                let mut jitter: Vec<(usize, u64)> = order.iter().map(|i| (*i, rng.next_u64())).collect();
                jitter.sort_by(|(a, ja), (b, jb)| {
                    let (ea, eb) = (&entries[*a], &entries[*b]);
                    match (rank(ea), rank(eb)) {
                        (Some(x), Some(y)) => x.cmp(&y),
                        (Some(_), None) => std::cmp::Ordering::Less,
                        (None, Some(_)) => std::cmp::Ordering::Greater,
                        (None, None) => eb.skill.partial_cmp(&ea.skill).unwrap_or(std::cmp::Ordering::Equal).then(ja.cmp(jb)),
                    }
                });
                order = jitter.into_iter().map(|(i, _)| i).collect();
                // Arthur is always in the top half
                if let Some(p) = order.iter().position(|i| entries[*i].id == ARTHUR) {
                    let half = (order.len() / 2).max(1);
                    if p >= half {
                        let a = order.remove(p);
                        order.insert(half - 1, a);
                    }
                }
            }
        }
        for (seed, i) in order.into_iter().enumerate() {
            entries[i].seed = seed;
        }
        Tournament { info, entries, round: 0, rng, out_counter: 0, done: false }
    }

    pub fn finished(&self) -> bool {
        self.done
    }

    pub fn player(&self) -> usize {
        self.entries.iter().position(|e| e.player).unwrap_or(0)
    }

    fn alive_in(&self, bracket: u8) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.entries.len()).filter(|i| self.entries[*i].alive() && self.entries[*i].bracket == bracket).collect();
        v.sort_by_key(|i| self.entries[*i].seed);
        v
    }

    /// The pairings of the next round, or `None` when the tournament is over (one competitor left).
    pub fn plan_round(&mut self) -> Option<Round> {
        if self.done {
            return None;
        }
        // a lower bracket that nothing feeds any more and has one survivor: it climbs back into the bracket above
        loop {
            let mut moved = false;
            for b in 1..=2u8 {
                let pool = self.alive_in(b);
                if pool.len() == 1 && self.alive_in(b - 1).is_empty() {
                    self.entries[pool[0]].bracket = b - 1;
                    moved = true;
                }
            }
            if !moved {
                break;
            }
        }
        let alive: Vec<usize> = (0..self.entries.len()).filter(|i| self.entries[*i].alive()).collect();
        if alive.len() <= 1 {
            self.done = true;
            return None;
        }
        let mut pairings = Vec::new();
        let mut byes = Vec::new();
        for b in 0..=2u8 {
            let mut pool = self.alive_in(b);
            if pool.len() < 2 {
                continue;
            }
            if pool.len() % 2 == 1 {
                byes.push(pool.remove(0)); // the best seed rests
            }
            let n = pool.len();
            for i in 0..n / 2 {
                pairings.push(Pairing { a: pool[i], b: pool[n - 1 - i], bracket: b });
            }
        }
        if pairings.is_empty() {
            // no bracket has two left: the best two survivors play the final
            let mut rest = alive;
            rest.sort_by_key(|i| (self.entries[*i].bracket, self.entries[*i].seed));
            pairings.push(Pairing { a: rest[0], b: rest[1], bracket: self.entries[rest[0]].bracket });
            byes = rest[2..].to_vec();
        }
        self.round += 1;
        Some(Round { number: self.round, pairings, byes })
    }

    /// Who wins a match the player is not in.
    fn decide(&mut self, a: usize, b: usize) -> usize {
        let (ea, eb) = (&self.entries[a], &self.entries[b]);
        // Arthur is maxed out: nobody but the player beats him
        if ea.id == ARTHUR && !eb.player {
            return a;
        }
        if eb.id == ARTHUR && !ea.player {
            return b;
        }
        let p_a = 1.0 / (1.0 + (-(ea.skill - eb.skill) * 5.0).exp());
        if self.rng.f32() < p_a {
            a
        } else {
            b
        }
    }

    /// Finish the round: `players_winner` is the winner (an entry index) of the player's match if it had one; every other match is decided here. Returns every
    /// match as (winner, loser).
    pub fn finish_round(&mut self, round: &Round, players_winner: Option<usize>) -> Vec<(usize, usize)> {
        let mut results = Vec::new();
        for p in &round.pairings {
            let players = self.entries[p.a].player || self.entries[p.b].player;
            let w = match (players, players_winner) {
                (true, Some(w)) if w == p.a || w == p.b => w,
                _ => self.decide(p.a, p.b),
            };
            let l = if w == p.a { p.b } else { p.a };
            results.push((w, l));
        }
        // apply, and number those who go out worst seed first, so a better seed places higher among the ones out together
        let mut out_now: Vec<usize> = Vec::new();
        for &(w, l) in &results {
            let below_w = self.entries[w].bracket >= 1;
            let ew = &mut self.entries[w];
            ew.played += 1;
            ew.wins += 1;
            if below_w {
                ew.wins_below += 1;
            }
            let el = &mut self.entries[l];
            el.played += 1;
            el.losses += 1;
            if el.losses >= ELIMINATIONS {
                el.out_round = Some(round.number);
                out_now.push(l);
            } else {
                el.bracket = (el.bracket + 1).min(2);
            }
        }
        out_now.sort_by_key(|i| std::cmp::Reverse(self.entries[*i].seed));
        for i in out_now {
            self.entries[i].out_order = Some(self.out_counter);
            self.out_counter += 1;
        }
        if self.entries.iter().filter(|e| e.alive()).count() <= 1 {
            self.done = true;
        }
        results
    }

    /// The final order, best first (the champion, then the last out, and so on). Only once the tournament is finished; before it the ones still in come first by
    /// fewest losses then seed.
    pub fn placements(&self) -> Vec<usize> {
        let mut v: Vec<usize> = (0..self.entries.len()).collect();
        v.sort_by(|&a, &b| {
            let (ea, eb) = (&self.entries[a], &self.entries[b]);
            match (ea.alive(), eb.alive()) {
                (true, false) => std::cmp::Ordering::Less,
                (false, true) => std::cmp::Ordering::Greater,
                (true, true) => ea.losses.cmp(&eb.losses).then(ea.seed.cmp(&eb.seed)),
                (false, false) => eb.out_order.cmp(&ea.out_order),
            }
        });
        v
    }

    /// The ids in placement order: what the next tournament is seeded from.
    pub fn result_ids(&self) -> Vec<String> {
        self.placements().into_iter().map(|i| self.entries[i].id.clone()).collect()
    }

    /// Play the whole thing with the player winning every match they are in, or losing every one: for tests and for "skip".
    pub fn run_all(&mut self, player_wins: bool) {
        let mut guard = 0;
        while let Some(r) = self.plan_round() {
            let pw = r.players_match(self).map(|p| if player_wins { self.player_of(p) } else { self.other_of(p) });
            self.finish_round(&r, pw);
            guard += 1;
            assert!(guard < 500, "a tournament must end");
        }
    }

    fn player_of(&self, p: Pairing) -> usize {
        if self.entries[p.a].player {
            p.a
        } else {
            p.b
        }
    }
    fn other_of(&self, p: Pairing) -> usize {
        if self.entries[p.a].player {
            p.b
        } else {
            p.a
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::roster::roster_for;
    use crate::schedule::info;

    fn make(n: u32, seed: u64, prev: Option<&[String]>) -> Tournament {
        let i = info(n);
        Tournament::new(i, &roster_for(i.grand), 0.5, prev, seed)
    }

    #[test]
    fn the_first_seeding_is_random_with_arthur_on_top_and_replays_from_the_seed() {
        let a = make(1, 7, None);
        let b = make(1, 7, None);
        let c = make(1, 8, None);
        let order = |t: &Tournament| -> Vec<String> {
            let mut v: Vec<&Entry> = t.entries.iter().collect();
            v.sort_by_key(|e| e.seed);
            v.iter().map(|e| e.id.clone()).collect()
        };
        assert_eq!(order(&a)[0], "arthur");
        assert_eq!(order(&a), order(&b), "the same seed seeds the same");
        assert_ne!(order(&a), order(&c), "another seed shuffles differently");
        assert_eq!(a.entries.len(), 23, "22 characters and the player");
        assert_eq!(make(8, 1, None).entries.len(), 28, "the Grand Championship adds the five");
    }

    #[test]
    fn nobody_is_out_before_a_third_defeat_and_a_defeat_drops_them_a_bracket() {
        let mut t = make(1, 3, None);
        let mut guard = 0;
        while let Some(r) = t.plan_round() {
            let pw = r.players_match(&t).map(|p| t.other_of(p)); // the player loses every match
            t.finish_round(&r, pw);
            for e in &t.entries {
                assert_eq!(e.alive(), e.losses < ELIMINATIONS, "{} has {} losses", e.name, e.losses);
                if e.alive() {
                    assert!(e.bracket <= 2 && e.bracket as u8 <= e.losses.max(e.bracket), "{}", e.name);
                }
            }
            guard += 1;
            assert!(guard < 200);
        }
        let player = &t.entries[t.player()];
        assert_eq!(player.losses, 3, "a player who loses everything is out on the third defeat");
        assert_eq!(player.played, 3, "and plays exactly three matches: one per bracket");
    }

    #[test]
    fn the_lower_brackets_start_late_and_the_winners_of_the_lower_ones_climb_back() {
        let mut t = make(1, 11, None);
        let r1 = t.plan_round().unwrap();
        assert!(r1.pairings.iter().all(|p| p.bracket == 0), "round 1 is all winners' bracket: the losers' bracket has not started");
        let w = r1.players_match(&t).map(|p| t.player_of(p));
        t.finish_round(&r1, w);
        let r2 = t.plan_round().unwrap();
        assert!(r2.pairings.iter().any(|p| p.bracket == 1), "the losers' bracket starts in round 2");
        assert!(r2.pairings.iter().all(|p| p.bracket != 2), "and the loser-loser bracket not before the losers' bracket has losers");
        // run it out: the survivor of a lower bracket that nothing feeds any more climbs back up, keeping its defeats (looked for right after each round is planned)
        let mut climbed = false;
        for seed in 0..30u64 {
            let mut t = make(1, seed, None);
            while let Some(r) = t.plan_round() {
                climbed |= t.entries.iter().any(|e| e.alive() && e.losses > e.bracket);
                let w = r.players_match(&t).map(|p| t.player_of(p));
                t.finish_round(&r, w);
            }
            assert_eq!(t.entries.iter().filter(|e| e.alive()).count(), 1, "seed {seed} ends with one left");
        }
        assert!(climbed, "somebody came back up into a higher bracket with defeats behind them");
    }

    #[test]
    fn arthur_is_never_beaten_by_anyone_but_the_player_and_always_finishes_in_the_top_half() {
        for seed in 0..40u64 {
            for grand in [1u32, 8] {
                let mut t = make(grand, seed, None);
                t.run_all(false); // the player loses every match
                let places = t.placements();
                let arthur = places.iter().position(|i| t.entries[*i].id == "arthur").unwrap();
                assert!(arthur < t.entries.len() / 2, "seed {seed}: Arthur placed {arthur}");
                assert_eq!(arthur, 0, "nobody but the player beats him, so with the player losing he wins it all (seed {seed})");
            }
        }
    }

    #[test]
    fn a_player_who_wins_every_match_is_the_champion_and_everyone_gets_a_place() {
        for seed in 0..20u64 {
            let mut t = make(2, seed, None);
            t.run_all(true);
            let places = t.placements();
            assert_eq!(places.len(), t.entries.len());
            assert!(t.entries[places[0]].player, "a player who never loses is the champion (seed {seed})");
            assert_eq!(t.entries[places[0]].losses, 0);
            let mut seen = places.clone();
            seen.sort();
            seen.dedup();
            assert_eq!(seen.len(), places.len(), "every competitor has exactly one place");
            assert_eq!(t.entries.iter().filter(|e| e.alive()).count(), 1);
        }
    }

    #[test]
    fn the_next_tournament_is_seeded_from_the_last_result_with_arthur_kept_in_the_top_half() {
        let mut first = make(1, 5, None);
        first.run_all(true);
        let ids = first.result_ids();
        let second = make(2, 5, Some(&ids));
        let mut order: Vec<&Entry> = second.entries.iter().collect();
        order.sort_by_key(|e| e.seed);
        assert_eq!(order[0].id, ids[0], "the winner is seed 1 and so meets the lowest loser");
        assert_eq!(order[order.len() - 1].id, *ids.last().unwrap());
        // the winner's first match is against the worst seed
        let mut t2 = make(2, 5, Some(&ids));
        let r = t2.plan_round().unwrap();
        let top = t2.entries.iter().position(|e| e.seed == 0).unwrap();
        let bottom = t2.entries.iter().position(|e| e.seed == t2.entries.len() - 1).unwrap();
        let first_pair = r.pairings.iter().find(|p| p.a == top || p.b == top);
        assert!(first_pair.is_some_and(|p| p.a == bottom || p.b == bottom) || r.byes.contains(&top), "best seed against the worst, or a bye");
        // Arthur finished last once (a made-up result): he is still seeded in the top half
        let mut bad = ids.clone();
        bad.retain(|i| i != "arthur");
        bad.push("arthur".to_string());
        let s = make(2, 5, Some(&bad));
        let a = s.entries.iter().find(|e| e.id == "arthur").unwrap();
        assert!(a.seed < s.entries.len() / 2);
        // newcomers (the Grand five in the Grand Championship) are seeded after those who were there
        let grand = make(8, 5, Some(&ids));
        let newcomers: Vec<usize> =
            grand.entries.iter().filter(|e| ["dan", "evan", "hrothgar", "frank", "joe"].contains(&e.id.as_str())).map(|e| e.seed).collect();
        assert!(newcomers.iter().all(|s| *s >= 22), "{newcomers:?}");
    }

    #[test]
    fn byes_go_to_the_best_seed_of_an_odd_bracket() {
        let mut t = make(1, 9, None); // 23 entrants: odd
        let r = t.plan_round().unwrap();
        assert_eq!(r.byes.len(), 1);
        let best = t.entries.iter().position(|e| e.seed == 0).unwrap();
        assert_eq!(r.byes[0], best, "the top seed rests");
        assert_eq!(r.pairings.len(), 11);
    }

    #[test]
    fn the_whole_thing_is_deterministic() {
        let go = || {
            let mut t = make(4, 99, None);
            t.run_all(false);
            t.result_ids()
        };
        assert_eq!(go(), go());
    }
}
