//! The control messages (JSON in a [`crate::wire::CONTROL`] frame), the server's settings, and the check a bot must pass to be seated.

use serde::{Deserialize, Serialize};

/// What a server runner sets (`pixbots --server --league rare --budget 400 ...`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    /// Shown in the server browser.
    pub name: String,
    pub port: u16,
    /// The most players seated (2 to 16).
    pub max_players: u8,
    /// A match starts when at least this many are seated and every one of them is ready.
    pub min_players: u8,
    /// The league: the highest rarity a part may have (0 Common .. 4 Mythic), as in the tournaments.
    pub league: u8,
    /// The highest rarity a tile may have, if the runner wants tiles capped too (None: any; plumbing never counts).
    pub tile_cap: Option<u8>,
    /// The displacement budget (total part volume, `pixbots_build::displacement`); 0 = the league's own budget.
    pub budget: u32,
    /// A lobby server to register with ("host:port"), if any.
    pub lobby: Option<String>,
    /// Seconds a match may last before the bot with the most of itself left wins (0: no limit).
    pub time_limit: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Settings { name: "Pixbots LAN game".into(), port: crate::GAME_PORT, max_players: 8, min_players: 2, league: 4, tile_cap: None, budget: 0, lobby: None, time_limit: 300 }
    }
}

impl Settings {
    /// The budget in force: the runner's, or the league's.
    pub fn budget_in_force(&self) -> u32 {
        if self.budget > 0 {
            self.budget
        } else {
            pixbots_build::displacement::budget(self.league.min(4))
        }
    }
}

/// How a player's bot looks to the others: its body kit (`KitSet::to_text`) and its paint (primary, secondary, accent). Only drawn,
/// never part of the world.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize, Default)]
#[serde(default)]
pub struct Look {
    pub kit: String,
    pub paint: Option<[[f32; 3]; 3]>,
}

/// A seat at the table.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Seat {
    pub slot: u8,
    pub name: String,
    pub ready: bool,
    /// The bot's displacement (for the lobby list).
    pub displacement: u32,
}

/// A player as the match starts: the build is the bot's JSON (`pixbots_build::save::to_json`).
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Entrant {
    pub slot: u8,
    pub name: String,
    pub build: String,
    #[serde(default)]
    pub look: Look,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(tag = "t")]
pub enum Control {
    // client to server
    /// Join: the protocol version, the sim's fingerprint (`setup::fingerprint`, so only identical sims play together), a name and the bot.
    Hello { version: u32, fingerprint: u64, name: String, build: String, #[serde(default)] look: Look },
    Ready { ready: bool },
    /// The client's world hash after `tick` (sent every [`HASH_EVERY`] ticks).
    Hash { tick: u32, hash: u64 },
    // server to client
    Welcome { slot: u8, settings: Settings },
    Reject { reason: String },
    /// Who is seated (sent on every change while waiting).
    Seats { seats: Vec<Seat> },
    /// The match begins: build the world with `setup::world(seed, entrants)`; ticks follow, the first numbered 0.
    /// `you` is the receiver's own bot (its index in `entrants`, which is its index in the world).
    Start { seed: u64, entrants: Vec<Entrant>, you: u8 },
    /// A client's world went its own way at `tick` (the match goes on; the server's world is the one that counts).
    Desync { tick: u32, slot: u8 },
    /// The match is over: the winner's slot (None: nobody left standing), and the seats go back to waiting.
    Over { winner: Option<u8>, name: String },
    /// Anything to show the player (someone joined, left, ...).
    Note { text: String },
}

/// How often clients report their hash.
pub const HASH_EVERY: u32 = 60;

/// Whether a bot may be seated under these settings: every part and tile within the league's rarity, the whole within the displacement
/// budget. Err says why not, in words for the player.
pub fn check_bot(build_json: &str, s: &Settings) -> Result<(pixbots_build::Build, u32), String> {
    let b = pixbots_build::load::parse_build(build_json).map_err(|e| format!("the bot could not be read: {e}"))?;
    let names = ["Common", "Uncommon", "Rare", "Legendary", "Mythic"];
    let league = s.league.min(4);
    if b.part(pixbots_build::BodySlot::Torso).is_none() {
        return Err("the bot has no torso".into());
    }
    for p in &b.parts {
        if p.rarity > league {
            return Err(format!("this server's league is {}: your {:?} is {}", names[league as usize], p.slot, names[p.rarity.min(4) as usize]));
        }
        // the part's own plumbing (its reactor, links and fixed tiles) comes with the part and is not counted
        let plumbing = |t: &pixbots_build::model::Tile| t.is_fixed || pixbots_build::flow::is_link(&t.tile_type) || pixbots_build::flow::is_reactor(&t.tile_type);
        if let Some(cap) = s.tile_cap.map(|c| c.min(4)) {
            if let Some(t) = p.tiles.iter().find(|t| t.rarity > cap && !plumbing(t)) {
                return Err(format!("this server allows {} tiles at most: your {} is {}", names[cap as usize], t.tile_type, names[t.rarity.min(4) as usize]));
            }
        }
    }
    let d = pixbots_build::displacement::of(&b);
    let budget = s.budget_in_force();
    if d > budget {
        return Err(format!("your bot displaces {d}; this server allows {budget}"));
    }
    Ok((b, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    const STARTER: &str = include_str!("../../../config/builds/starter.json");

    #[test]
    fn the_starter_is_seated_anywhere_and_a_tight_budget_or_league_turns_bots_away() {
        let s = Settings::default();
        assert!(check_bot(STARTER, &s).is_ok());
        let r = check_bot(STARTER, &Settings { league: 0, ..s.clone() });
        assert!(r.is_ok(), "the starter is all common: {:?}", r.err());
        let tight = Settings { budget: 10, ..s.clone() };
        assert!(check_bot(STARTER, &tight).unwrap_err().contains("allows 10"));
        // tiles capped: the starter's uncommon amplifiers are turned away at common, its rare infuser at uncommon; at rare it is seated
        // (its rare reactor is plumbing and never counts)
        let e = check_bot(STARTER, &Settings { tile_cap: Some(0), ..s.clone() }).unwrap_err();
        assert!(e.contains("Uncommon"), "{e}");
        assert!(check_bot(STARTER, &Settings { tile_cap: Some(1), ..s.clone() }).unwrap_err().contains("Rare"));
        assert!(check_bot(STARTER, &Settings { tile_cap: Some(2), ..s.clone() }).is_ok());
        // a rare part in a common league
        let mut b = pixbots_build::load::parse_build(STARTER).unwrap();
        b.parts[1].rarity = 2;
        let e = check_bot(&pixbots_build::save::to_json(&b), &Settings { league: 0, ..s.clone() }).unwrap_err();
        assert!(e.contains("Common") && e.contains("Rare"), "{e}");
        assert!(check_bot("not a bot", &s).is_err());
    }

    #[test]
    fn control_messages_are_tagged_json() {
        let j = serde_json::to_string(&Control::Ready { ready: true }).unwrap();
        assert_eq!(j, r#"{"t":"Ready","ready":true}"#);
        let back: Control = serde_json::from_str(r#"{"t":"Hash","tick":60,"hash":18446744073709551615}"#).unwrap();
        assert_eq!(back, Control::Hash { tick: 60, hash: u64::MAX });
    }
}
