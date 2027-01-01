//! The championships in the game (`docs/CHAMPIONSHIPS.md`): drives the pure bracket of `pixbots_tournament` from the frame loop. A tournament comes after every 25th wave
//! and does not advance the wave number. The shop board shows the bracket; Enter plays the player's next match, which is a wave against one named character, ended
//! by a kill (the sim's match mode). Prizes go into the haul; the champion kit is a trophy (the kits themselves are P3.10).

use crate::enemies::Roster;
use pixbots_build::BodySlot;
use pixbots_director::{SquadPlan, Tactic, WavePlan};
use pixbots_sim::{ComponentDrop, EnemyTemplate, LootDrop, LootTile};
use pixbots_tournament::{award_for, info, roster_for, Award, Fill, Prize, Round, Slot, Tournament, TournamentInfo, BRANDS};

/// What the characters table (`config/tables/characters.json`) says about each id beyond the roster's own fields.
#[derive(Clone, Debug, Default)]
pub struct Extra {
    role: Option<String>,
    archetype: Option<String>,
    scheme: Option<[String; 3]>,
}

fn extras() -> &'static std::sync::Mutex<std::collections::HashMap<String, Extra>> {
    static E: std::sync::OnceLock<std::sync::Mutex<std::collections::HashMap<String, Extra>>> = std::sync::OnceLock::new();
    E.get_or_init(Default::default)
}

const EMBEDDED_CHARACTERS: &str = include_str!("../../../config/tables/characters.json");

/// Parse a characters table: the competitors and what else it says about each. A table that does not parse is an error naming what is wrong.
pub fn parse_characters(text: &str) -> Result<(Vec<pixbots_tournament::roster::Competitor>, Vec<(String, Extra)>), String> {
    let v: serde_json::Value = serde_json::from_str(text).map_err(|e| e.to_string())?;
    let list = v.get("competitors").and_then(|c| c.as_array()).ok_or("the table has no \"competitors\" list")?;
    let mut comps = Vec::new();
    let mut extra = Vec::new();
    for c in list {
        let id = c.get("id").and_then(|x| x.as_str()).filter(|s| !s.is_empty()).ok_or("a competitor has no id")?;
        let name = c.get("name").and_then(|x| x.as_str()).unwrap_or(id);
        let skill = c.get("skill").and_then(|x| x.as_f64()).ok_or_else(|| format!("{id}: no skill"))? as f32;
        if !(0.0..=1.0).contains(&skill) {
            return Err(format!("{id}: skill must be 0 to 1"));
        }
        if comps.iter().any(|x: &pixbots_tournament::roster::Competitor| x.id == id) {
            return Err(format!("{id} is in the table twice"));
        }
        let role = c.get("role").and_then(|x| x.as_str()).map(String::from);
        if let Some(r) = &role {
            if pixbots_build::tables::role(r).is_none() {
                return Err(format!("{id}: there is no enemy role {r:?} in enemy_roles.json"));
            }
        }
        let scheme =
            c.get("scheme").and_then(|x| x.as_array()).filter(|a| a.len() == 3).map(|a| [0, 1, 2].map(|i| a[i].as_str().unwrap_or("primer").to_string()));
        comps.push(pixbots_tournament::roster::leak(id, name, skill, c.get("grand_only").and_then(|x| x.as_bool()).unwrap_or(false)));
        extra.push((id.to_string(), Extra { role, archetype: c.get("archetype").and_then(|x| x.as_str()).map(String::from), scheme }));
    }
    if comps.len() < 8 {
        return Err("a tournament needs at least eight competitors".into());
    }
    if !comps.iter().any(|c| c.id == pixbots_tournament::roster::ARTHUR) {
        return Err("the table needs Arthur (id \"arthur\"): the strongest of the rest".into());
    }
    Ok((comps, extra))
}

/// Load the characters table (through the mod overlay, else the built-in one) and hand the roster to the tournament crate. Call once at startup.
pub fn load_table() {
    let text = pixbots_build::modfs::read_to_string("config/tables/characters.json").ok();
    let parsed = text.as_deref().map(parse_characters);
    let (comps, extra) = match parsed {
        Some(Ok(p)) => p,
        other => {
            if let Some(Err(e)) = other {
                eprintln!("[tables] config/tables/characters.json: {e} (using the built-in roster)");
            }
            parse_characters(EMBEDDED_CHARACTERS).expect("the built-in characters table parses")
        }
    };
    pixbots_tournament::roster::set(comps);
    let mut m = extras().lock().unwrap_or_else(std::sync::PoisonError::into_inner);
    m.clear();
    m.extend(extra);
}

fn extra_of(id: &str) -> Option<Extra> {
    extras().lock().unwrap_or_else(std::sync::PoisonError::into_inner).get(id).cloned()
}

/// What a character fights with: one of the five roles of the enemy roster (the cast's looks and G's archetypes decide which).
pub fn role_of(id: &str) -> &'static str {
    if let Some(r) = extra_of(id).and_then(|e| e.role).and_then(|r| pixbots_build::tables::role(&r)) {
        return r.name.as_str();
    }
    match id {
        "luna" | "zane" | "jin" | "rex" | "silas" | "influencer" | "evan" => "assassin",
        "arthur" | "sammy" | "grog" | "cosplayer" | "tiny_kid" => "gunner",
        "declan" | "rudy" | "professor_p" | "band_kid" | "hrothgar" => "pyro",
        "leo" | "beatrice" | "maya" | "joe" => "ranger",
        _ => "warden", // vance, chloe, coach, hall monitor, dan, frank
    }
}

/// The Grand five's own fighting styles (the user, 2026-11-25), laid over their role's design: Dan the barbarian ("brute+": a wall that wades in), Hrothgar the
/// wizard (every element, and fireballs), Evan the rogue (stealthy: quick, close, a few quick bursts, and a Cloak Generator), Frank the wildcard (an all-rounder: the middle of
/// everything) and Joe the ranger (the ranger role as it is).
pub fn archetype_of(id: &str) -> Option<&'static str> {
    if let Some(a) = extra_of(id).and_then(|e| e.archetype) {
        return ["barbarian", "wizard", "rogue", "wildcard", "ranger"].into_iter().find(|k| *k == a);
    }
    match id {
        "dan" => Some("barbarian"),
        "hrothgar" => Some("wizard"),
        "evan" => Some("rogue"),
        "frank" => Some("wildcard"),
        "joe" => Some("ranger"),
        _ => None,
    }
}

/// A character's own wobble (the user, 2026-11-25: "some wobbliness/personal signature about their designs"): the same every time for the same character, different
/// between characters. Armour, damage, speed, the range they like to fight at, how much they strafe, their aim and their burst rhythm each drift by up to about
/// a fifth, so two bots on the same role design still feel like two people. (A made design per character replaces this with real signature parts, P3.12.)
pub fn signature(id: &str, t: &mut EnemyTemplate) {
    let mut h: u64 = 0xcbf29ce484222325;
    for b in id.bytes() {
        h = (h ^ b as u64).wrapping_mul(0x100000001b3);
    }
    let mut next = || {
        h ^= h >> 29;
        h = h.wrapping_mul(0xbf58476d1ce4e5b9);
        h ^= h >> 32;
        (h & 0xffff) as f32 / 65535.0 * 2.0 - 1.0 // -1..1
    };
    let hp = 1.0 + 0.15 * next();
    let dmg = 1.0 + 0.15 * next();
    let spd = 1.0 + 0.12 * next();
    for c in t.spec.cubes.iter_mut() {
        c.hp *= hp;
    }
    for m in t.mounts.iter_mut() {
        m.damage *= dmg;
        m.interval *= 1.0 + 0.1 * next();
    }
    t.mobility.speed *= spd;
    let a = &mut t.ai;
    a.preferred_range *= 1.0 + 0.2 * next();
    a.strafe = (a.strafe + 0.2 * next()).clamp(0.05, 1.0);
    a.aim_noise = (a.aim_noise * (1.0 + 0.4 * next())).max(0.01);
    a.burst_on = ((a.burst_on as f32 * (1.0 + 0.3 * next())) as u32).max(8);
    a.burst_off = ((a.burst_off as f32 * (1.0 + 0.3 * next())) as u32).max(8);
}

/// An archetype's changes to a match bot (after the league's rarity and `h4x`).
fn apply_archetype(arch: &str, t: &mut EnemyTemplate) {
    match arch {
        // brute+: half again the armour, the mounts a little stronger, and it walks straight in and keeps firing
        "barbarian" => {
            for c in t.spec.cubes.iter_mut() {
                c.hp *= 1.5;
            }
            for m in t.mounts.iter_mut() {
                m.damage *= 1.15;
            }
            t.ai = pixbots_sim::AiParams {
                preferred_range: 28.0,
                strafe: 0.15,
                aim_noise: 0.05,
                burst_on: 90,
                burst_off: 15,
                lead: 0.0,
                chase_below: 0.0,
                mirror: 0.0,
                focus: 0.0,
                irregular: false,
                wariness: 0.25,
            };
        }
        // wizard: each mount a different element in turn, every other one a fireball (an explosive shell), and it stays back casting
        "wizard" => {
            for (i, m) in t.mounts.iter_mut().enumerate() {
                m.elem = 1 + (i as u8 * 3) % 9;
                if i % 2 == 0 {
                    m.kind = pixbots_sim::weapons::WeaponKind::Explosive;
                    m.elem = 2; // fire
                }
            }
            t.ai = pixbots_sim::AiParams {
                preferred_range: 110.0,
                strafe: 0.5,
                aim_noise: 0.03,
                burst_on: 45,
                burst_off: 45,
                lead: 0.0,
                chase_below: 0.0,
                mirror: 0.0,
                focus: 0.0,
                irregular: false,
                wariness: 0.7,
            };
        }
        // rogue: quick, circling close, an accurate short burst then gone
        "rogue" => {
            t.cloak = true;
            t.mobility.speed *= 1.3;
            t.mobility.accel *= 1.3;
            t.ai = pixbots_sim::AiParams {
                preferred_range: 35.0,
                strafe: 1.0,
                aim_noise: 0.015,
                burst_on: 18,
                burst_off: 45,
                lead: 0.0,
                chase_below: 0.0,
                mirror: 0.0,
                focus: 0.0,
                irregular: false,
                wariness: 0.85,
            };
        }
        // wildcard: the all-rounder, the middle of everything
        "wildcard" => t.ai = pixbots_sim::AiParams::default(),
        _ => {}
    }
}

/// A named character's own paint: three pots from the rack, the same for the same character every time. Arthur wears gold and ink, the Grand five their own.
pub fn scheme_of(id: &str) -> [[f32; 3]; 3] {
    let pot = |name: &str| {
        let p = pixbots_build::paint::POTS.iter().find(|p| p.id == name).unwrap_or(&pixbots_build::paint::POTS[0]);
        [p.rgb[0] as f32 / 255.0, p.rgb[1] as f32 / 255.0, p.rgb[2] as f32 / 255.0]
    };
    if let Some(sc) = extra_of(id).and_then(|e| e.scheme) {
        return [pot(&sc[0]), pot(&sc[1]), pot(&sc[2])];
    }
    match id {
        "arthur" => [pot("sun"), pot("ink"), pot("bone")],
        "dan" => [pot("cherry"), pot("ink"), pot("bone")],
        "hrothgar" => [pot("grape"), pot("navy"), pot("sun")],
        "evan" => [pot("ink"), pot("pond"), pot("moss")],
        "frank" => [pot("sky"), pot("navy"), pot("bone")],
        "joe" => [pot("moss"), pot("pond"), pot("sun")],
        _ => {
            let mut h: u32 = 2166136261;
            for b in id.bytes() {
                h = (h ^ b as u32).wrapping_mul(16777619);
            }
            let n = pixbots_build::paint::POTS.len() as u32 - 1;
            let pick = |k: u32| pixbots_build::paint::POTS[1 + ((h >> (k * 8)) % n) as usize].rgb.map(|c| c as f32 / 255.0);
            [pick(0), pick(1), pick(2)]
        }
    }
}

/// A character's look in a league of `rarity`: their role's kit at the league's tier (Arthur, the champion, wears the champion kit) and their own paint.
pub fn look_of(id: &str, role: &str, rarity: u8) -> crate::enemies::Look {
    let mut kit = crate::enemies::role_kit(role);
    // Arthur is the reigning Grand Champion: he wears the crowned kit
    kit.tier = if id == "arthur" { pixbots_build::kit_tier::champion_tier(pixbots_build::kit_tier::GRAND) } else { rarity.min(4) };
    crate::enemies::Look { kit, scheme: scheme_of(id) }
}

/// What a character says as they step up to the line (the cutout scene before a match, P3.11): chosen by how your matches with them have gone
/// (`rivals.rs`, `config/tables/rival_lines.json`), so nobody claims a record you have already broken.
pub fn intro_lines(id: &str, role: &str, name: &str) -> Vec<String> {
    let rec = crate::warroom::data_dir().and_then(|d| crate::rivals::load(&d).get(id).copied()).unwrap_or_default();
    crate::rivals::lines(id, role, name, &rec)
}

/// The cutout scene before a match (P3.11): the opponent walks up to the counter, says their lines and steps back. `colour` is their main paint (a `#rrggbb`
/// bell when they have no figure of their own).
pub fn intro_scene(id: &str, name: &str, role: &str, colour: [f32; 3]) -> String {
    let esc = |s: &str| s.replace('\\', "\\\\").replace('"', "\\\"");
    let hex = format!("#{:02x}{:02x}{:02x}", (colour[0] * 255.0) as u8, (colour[1] * 255.0) as u8, (colour[2] * 255.0) as u8);
    let figure = if crate::cast::Person::parse(id).is_some() { format!(", \"figure\": \"kid:{id}\"") } else { String::new() };
    let mut steps = vec![
        "{ \"cmd\": \"shot\", \"name\": \"two\" }".to_string(),
        "{ \"cmd\": \"enter\", \"actor\": \"c\", \"from\": [1.08, 0.8], \"to\": [0.62, 0.8], \"duration\": 0.9 }".to_string(),
    ];
    for l in intro_lines(id, role, name) {
        steps.push(format!("{{ \"cmd\": \"say\", \"actor\": \"c\", \"name\": \"{}\", \"text\": \"{}\", \"auto\": 3.0 }}", esc(name), esc(&l)));
    }
    steps.push("{ \"cmd\": \"exit\", \"actor\": \"c\", \"to\": [1.1, 0.8], \"duration\": 0.7 }".to_string());
    format!("{{ \"background\": {{ \"scene\": \"shop\" }}, \"actors\": {{ \"c\": {{ \"scale\": 5, \"placeholder_color\": \"{hex}\"{figure} }} }}, \"steps\": [{}] }}", steps.join(", "))
}

/// How much tougher and harder-hitting a named character's bot is than a regular one: "a little h4x" (1.0 + half their skill, so Arthur is 1.5 and the Grand five
/// about 1.45).
pub fn h4x(skill: f32) -> f32 {
    1.0 + 0.5 * skill.clamp(0.0, 1.0)
}

/// The slots of a design, all of them (a named bot's every component is of the league's rarity).
pub const ALL_SLOTS: [BodySlot; 7] =
    [BodySlot::Torso, BodySlot::Head, BodySlot::LeftArm, BodySlot::RightArm, BodySlot::LeftLeg, BodySlot::RightLeg, BodySlot::Backpack];

/// A named character's bot for the league: their role's design with every component and tile at the league's rarity, made `h4x` tougher and stronger.
pub fn match_bot(roster: &Roster, id: &str, league_rarity: u8, wave: u32, packets: bool) -> Option<(pixbots_build::Build, EnemyTemplate, &'static str)> {
    let role = role_of(id);
    let base = roster.designs.iter().position(|(n, _)| *n == role)?;
    let skill = pixbots_tournament::roster::all().iter().find(|c| c.id == id).map_or(0.5, |c| c.skill);
    let (b, t) = roster.graded_template(base, &ALL_SLOTS, league_rarity)?;
    let (b, mut t) = match handbuilt(&b, id, league_rarity, wave) {
        // the shop's regulars build their own from wave 100 too (the user, 2026-11-29): one part of theirs is block-built
        Some(b2) => {
            let (b2, mut t2) = crate::enemies::finish(role, b2, packets);
            (t2.cloak, t2.smoke) = (t.cloak, t.smoke);
            (b2, t2)
        }
        None => (b, t),
    };
    let k = h4x(skill);
    for c in t.spec.cubes.iter_mut() {
        c.hp *= k;
    }
    for m in t.mounts.iter_mut() {
        m.damage *= k;
    }
    signature(id, &mut t);
    if let Some(a) = archetype_of(id) {
        apply_archetype(a, &mut t);
    }
    Some((b, t, role))
}

/// From wave 100 (the expert kit), a regular's bot with one part built block by block: their head or their backpack (the same one each time,
/// shaped the same each time), as big as the largest of the league's rarity, its old tiles laid back on it by the fill. None before wave 100,
/// or when the fill cannot lay the part (the bot is left as it was).
pub fn handbuilt(b: &pixbots_build::Build, id: &str, league_rarity: u8, wave: u32) -> Option<pixbots_build::Build> {
    let cap = pixbots_build::diy::kit_for(wave)?;
    let h = id.bytes().fold(2166136261u32, |a, c| (a ^ c as u32).wrapping_mul(16777619));
    let slot = if h % 2 == 0 { BodySlot::Head } else { BodySlot::Backpack };
    let old = b.part(slot)?;
    let mut fresh = pixbots_build::diy::built_like(old, h, cap.min(league_rarity.max(old.rarity)))?;
    fresh.rarity = fresh.rarity.max(old.rarity.min(cap));
    let stock: Vec<pixbots_build::autofill::StockItem> = old
        .tiles
        .iter()
        .filter(|t| !fresh.tiles.iter().any(|f| f.coord == t.coord && f.tile_type == t.tile_type))
        .map(|t| pixbots_build::autofill::StockItem::new(&t.tile_type, t.rarity, 1))
        .collect();
    let mut out = b.clone();
    *out.parts.iter_mut().find(|p| p.slot == slot)? = fresh;
    match pixbots_build::autofill::fill_slot(&out, slot, &stock, None) {
        Some(plan) => *out.parts.iter_mut().find(|p| p.slot == slot)? = plan.part,
        None => {
            // nothing to route (no energy reaches it): the old tiles go back where they were, where the built part has those hexes free
            let p = out.parts.iter_mut().find(|p| p.slot == slot)?;
            for t in &old.tiles {
                if p.hexes.contains(&t.coord) && !p.tiles.iter().any(|f| f.coord == t.coord) {
                    p.tiles.push(t.clone());
                }
            }
        }
    }
    Some(out)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    /// Before the first round: put up tiles for the champion kit, or play without.
    Ante,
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
    /// The tiles the player put up (out of the haul while the tournament runs). Empty: playing without the champion kit.
    pub stake: Vec<LootTile>,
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
        Some(Run { t, stage: Stage::Board, round: None, opponent: None, last: Vec::new(), info, stake: Vec::new() })
    }

    pub fn player_out(&self) -> bool {
        !self.t.entries[self.t.player()].alive()
    }

    /// What winning it all brings with the stake put up, or without: the same award, but the champion kit only for a stake.
    pub fn stakes_award(&self) -> (usize, Award) {
        let (place, mut a) = self.players_award();
        if self.stake.is_empty() && matches!(a.prize, Prize::ChampionKit { .. }) {
            a.prize = Prize::TilesOnly;
        }
        (place, a)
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
        self.last =
            results.iter().map(|(w, l)| format!("{} BEAT {}", self.t.entries[*w].name.to_uppercase(), self.t.entries[*l].name.to_uppercase())).collect();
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

/// The champion kit a first place wins: the sponsor's kit on every slot in the league's metal (the Grand Championship's is crowned), or none for any
/// other place.
pub fn champion_kit(a: &Award, info: &TournamentInfo) -> Option<pixbots_build::kit::KitSet> {
    let Prize::ChampionKit { sponsor, rarity } = a.prize else { return None };
    let league = if info.grand { pixbots_build::kit_tier::GRAND } else { rarity.min(4) };
    let mut k = pixbots_build::kit::KitSet::all(sponsor);
    k.tier = pixbots_build::kit_tier::champion_tier(league);
    Some(k)
}

/// The loot a prize turns into. A component comes as a part of the league's rarity built by the sponsor (its maker is carried in the seed), prefilled as its place
/// earned (`ComponentDrop::kit`: empty, less kitted or partly built, kitted or fully built). The champion kit is not loot: it is returned as the trophy line.
pub fn award_loot(a: &Award, info: &TournamentInfo, seed: u32) -> (Vec<LootDrop>, Option<String>) {
    let mut out: Vec<LootDrop> = Vec::new();
    let mut trophy = None;
    let brand = BRANDS.iter().position(|b| *b == info.sponsor).unwrap_or(0) as u32;
    let comp =
        |slot: u8, n: u32, kit: u8| ComponentDrop { slot, rarity: info.rarity, seed: (brand << 16) | ((seed.wrapping_add(n)) & 0xffff), prefix: "Prize", kit };
    match a.prize {
        Prize::ChampionKit { sponsor, .. } => {
            let tier = champion_kit(a, info).map_or(pixbots_build::kit_tier::CHAMPION, |k| k.tier);
            trophy = Some(format!("{} KIT: {}", pixbots_build::kit_tier::tier_name(tier), sponsor.to_uppercase()));
        }
        Prize::Component { slot, fill: f, .. } => {
            let (n, slots): (u32, &[u8]) = match slot {
                Slot::Backpack => (0, &[7]),
                Slot::Arm => (1, &[1, 2]),
                Slot::Leg => (2, &[3, 4]),
                Slot::Head => (3, &[5]),
            };
            // the component arrives prefilled: kitted arms loop, kitted legs and heads are shielded, a backpack is one of the shop's kits (`pixbots_build::kitted`)
            let kit = match f {
                Fill::Empty => 0,
                Fill::Partial => 1,
                Fill::Full => 2,
            };
            out.push(LootDrop::Component(comp(slots[(seed as usize) % slots.len()], n, kit)));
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
    WavePlan {
        boss: None,
        wave,
        squads: vec![SquadPlan {
            template: k,
            count: 1,
            tactic: Tactic::Swarm,
            bearing: std::f32::consts::PI * 0.5,
            spread: 4.0,
            per_bot: Vec::new(),
            ..Default::default()
        }],
    }
}

/// The text of the shop board: three columns (winners', losers', loser-loser) of the names still in, and the last round's results.
pub fn board_text(run: &Run) -> crate::hud::TournamentBoard {
    let p = run.t.player();
    let opp = run.opponent;
    let mut columns: Vec<(String, Vec<(String, u8)>)> =
        vec![("WINNERS".to_string(), Vec::new()), ("LOSERS".to_string(), Vec::new()), ("LOSER-LOSER".to_string(), Vec::new())];
    let mut order: Vec<usize> = (0..run.t.entries.len()).filter(|i| run.t.entries[*i].alive()).collect();
    order.sort_by_key(|i| run.t.entries[*i].seed);
    for i in order {
        let e = &run.t.entries[i];
        let mark = if i == p {
            2
        } else if Some(i) == opp {
            1
        } else {
            0
        };
        columns[e.bracket as usize]
            .1
            .push((format!("{}{}", e.name.to_uppercase(), if e.losses > 0 { format!(" ({})", e.losses) } else { String::new() }), mark));
    }
    let alive = run.t.entries.iter().filter(|e| e.alive()).count();
    let out: Vec<String> = {
        let mut o: Vec<&crate::tournament::Entry> = run.t.entries.iter().filter(|e| !e.alive()).collect();
        o.sort_by_key(|e| std::cmp::Reverse(e.out_order));
        o.iter().map(|e| e.name.to_uppercase()).collect()
    };
    let footer = match run.stage {
        Stage::Ante => "".to_string(),
        Stage::Board if run.player_out() => "YOU ARE OUT   ENTER: SEE THE RESULT".to_string(),
        Stage::Board if run.stake.is_empty() => "NO STAKE: NO CHAMPION KIT   ENTER: NEXT ROUND".to_string(),
        Stage::Board => format!("{} TILES STAKED: TOP {} WINS MORE   ENTER: NEXT ROUND", run.stake.len(), crate::stakes::PAID_PLACE),
        Stage::InMatch => "THE MATCH IS ON".to_string(),
        Stage::Results => "ENTER: TAKE YOUR PRIZE".to_string(),
    };
    crate::hud::TournamentBoard {
        title: format!(
            "{}   SPONSORED BY {}   ROUND {}   {} STILL IN",
            pixbots_tournament::schedule::league_name(&run.info),
            run.info.sponsor.to_uppercase(),
            run.t.round,
            alive
        ),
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
    use pixbots_tournament::roster::all;

    #[test]
    fn from_wave_100_a_regular_has_one_hand_built_part_with_its_tiles_back_on() {
        let b = pixbots_build::load::parse_build(include_str!("../../../config/builds/starter.json")).unwrap();
        assert!(handbuilt(&b, "frank", 2, 99).is_none(), "no DIY before the expert kit");
        for id in ["frank", "grog", "maya"] {
            let h = handbuilt(&b, id, 2, 105).expect(id);
            let built: Vec<_> = h.parts.iter().filter(|p| p.blocks.is_some()).collect();
            assert_eq!(built.len(), 1, "{id}: one part built");
            let p = built[0];
            assert_eq!(p.blocks.as_ref().unwrap().len(), p.hexes.len(), "{id}: the fill kept a block a hex");
            let old = b.part(p.slot).unwrap();
            assert!(p.tiles.len() >= old.tiles.len().min(pixbots_build::diy::seed(p.slot).unwrap().tiles.len()), "{id}: the plumbing kept");
            assert!(p.hexes.len() >= old.hexes.len(), "{id}: no smaller than the stock part");
            assert_eq!(h, handbuilt(&b, id, 2, 105).unwrap(), "{id}: the same each time");
        }
    }

    #[test]
    fn every_character_fights_with_a_role_of_the_roster() {
        for c in all().iter() {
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
    fn the_champion_kit_is_only_for_those_who_put_something_up() {
        let mut run = Run::start(25, 7, &[], 1.0).unwrap();
        while run.advance() != Step::Over {
            run.match_over(true);
        }
        let (place, with_none) = run.stakes_award();
        assert_eq!(place, 1);
        assert!(champion_kit(&with_none, &run.info).is_none(), "no stake, no kit");
        assert_eq!((with_none.tiles, with_none.signature), (run.players_award().1.tiles, run.players_award().1.signature), "the other prizes stay");
        run.stake = vec![LootTile::new("Amplifier", 0); 3];
        assert!(champion_kit(&run.stakes_award().1, &run.info).is_some());
    }

    #[test]
    fn a_prize_becomes_loot_and_the_champion_kit_becomes_a_trophy() {
        let i = info(2); // Uncommon, Aegis
        let (loot, trophy) = award_loot(&award_for(&i, 1, false, false), &i, 7);
        assert!(trophy.is_some_and(|t| t.contains("AEGIS") && t.contains("SILVER CHAMPION")), "the Uncommon league's kit is silver");
        let k = champion_kit(&award_for(&i, 1, false, false), &i).expect("first place wins the kit");
        assert_eq!((k.slots[0], k.tier), (Some("aegis"), pixbots_build::kit_tier::champion_tier(1)));
        assert!(champion_kit(&award_for(&i, 2, false, false), &i).is_none(), "only first place");
        assert!(loot.iter().any(|d| matches!(d, LootDrop::Tile(t) if t.tile_type == "Shield Generator")), "the sponsor's signature tile");
        let (loot, trophy) = award_loot(&award_for(&i, 2, false, false), &i, 7);
        assert!(trophy.is_none());
        let comps: Vec<&ComponentDrop> = loot.iter().filter_map(|d| if let LootDrop::Component(c) = d { Some(c) } else { None }).collect();
        assert_eq!((comps.len(), comps[0].slot, comps[0].rarity), (1, 7, 1), "a backpack of the league's rarity");
        assert_eq!(comps[0].maker(), 1, "built by the sponsor (Aegis is the second brand)");
        let kit = |place| {
            award_loot(&award_for(&i, place, false, false), &i, 7)
                .0
                .iter()
                .find_map(|d| if let LootDrop::Component(c) = d { Some(c.kit) } else { None })
                .unwrap()
        };
        assert_eq!((kit(2), kit(3), kit(4)), (2, 1, 0), "second place a fully built backpack, third a partly built one, fourth an empty one");
        assert_eq!((kit(5), kit(6), kit(11)), (2, 1, 0), "a kitted arm, a less kitted arm, an empty arm");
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

    #[test]
    fn the_grand_five_fight_in_their_own_styles() {
        let roster = Roster::load(0, true, 1, true);
        if roster.templates.is_empty() {
            return;
        }
        assert_eq!(role_of("dan"), "warden");
        let ai = |id: &str| match_bot(&roster, id, 3, 75, true).unwrap().1.ai;
        let hp = |id: &str| match_bot(&roster, id, 3, 75, true).unwrap().1.spec.cubes.iter().map(|c| c.hp).sum::<f32>();
        assert!(ai("dan").preferred_range < ai("frank").preferred_range, "the barbarian wades in");
        assert!(ai("evan").strafe > ai("frank").strafe && ai("evan").preferred_range < ai("frank").preferred_range, "the rogue circles close");
        assert!(hp("dan") > hp("frank") * 1.3, "brute+ is tougher than the all-rounder");
        let wiz = match_bot(&roster, "hrothgar", 3, 75, true).unwrap().1;
        if wiz.mounts.len() > 1 {
            assert!(wiz.mounts.iter().any(|m| m.kind == pixbots_sim::weapons::WeaponKind::Explosive), "fireballs");
            assert!(wiz.mounts.iter().map(|m| m.elem).collect::<std::collections::HashSet<_>>().len() > 1, "more than one element");
        }
    }

    #[test]
    fn every_character_has_a_signature_that_is_theirs_alone() {
        let roster = Roster::load(0, true, 1, true);
        if roster.templates.is_empty() {
            return;
        }
        let a = match_bot(&roster, "luna", 3, 75, true).unwrap().1;
        let b = match_bot(&roster, "zane", 3, 75, true).unwrap().1; // the same role (assassin)
        let a2 = match_bot(&roster, "luna", 3, 75, true).unwrap().1;
        assert_eq!(a.ai.preferred_range, a2.ai.preferred_range, "the same every time");
        assert!(a.ai.preferred_range != b.ai.preferred_range || a.ai.strafe != b.ai.strafe, "two assassins differ");
        let hp = |t: &EnemyTemplate| t.spec.cubes.iter().map(|c| c.hp).sum::<f32>();
        assert!(hp(&a) != hp(&b));
    }

    #[test]
    fn characters_have_their_own_paint_and_kit_tier() {
        assert_eq!(scheme_of("luna"), scheme_of("luna"));
        assert_ne!(scheme_of("luna"), scheme_of("zane"));
        assert_eq!(look_of("arthur", "gunner", 0).kit.tier, pixbots_build::kit_tier::MAX_TIER, "Arthur wears the Grand Champion's crown");
        assert_eq!(look_of("sammy", "gunner", 3).kit.tier, 3);
        assert!(!look_of("sammy", "gunner", 3).kit.is_bare(), "their role's kit");
    }

    #[test]
    fn every_character_has_an_intro_scene_the_player_can_play() {
        for c in all().iter() {
            let role = role_of(c.id);
            assert!(!intro_lines(c.id, role, c.name).is_empty(), "{}", c.id);
            let scene = pixbots_build::cutscene::parse_scene(&intro_scene(c.id, c.name, role, scheme_of(c.id)[0])).unwrap_or_else(|e| panic!("{}: {e}", c.id));
            assert!(scene.steps.len() >= 4 && scene.actors.len() == 1, "{}", c.id);
        }
        assert!(intro_lines("dan", "warden", "Dan")[0].contains("SMASH"));
    }

    #[test]
    fn the_characters_table_parses_and_a_bad_one_is_named() {
        let (c, e) = parse_characters(EMBEDDED_CHARACTERS).unwrap();
        assert_eq!(c.len(), 27);
        assert!(e.iter().any(|(id, x)| id == "dan" && x.archetype.as_deref() == Some("barbarian")));
        assert_eq!(
            c.iter().map(|c| c.id).collect::<Vec<_>>(),
            pixbots_tournament::roster::DEFAULT.iter().map(|c| c.id).collect::<Vec<_>>(),
            "the table is today's roster"
        );
        assert!(parse_characters("{}").unwrap_err().contains("competitors"));
        let no_arthur = EMBEDDED_CHARACTERS.replace("\"id\": \"arthur\"", "\"id\": \"artie\"");
        assert!(parse_characters(&no_arthur).unwrap_err().contains("Arthur"));
        let bad_role = EMBEDDED_CHARACTERS.replace("\"role\": \"ranger\"", "\"role\": \"wizardess\"");
        assert!(parse_characters(&bad_role).unwrap_err().contains("wizardess"));
        // the table agrees with the built-in role, archetype and paint choices for everyone
        load_table();
        for c in pixbots_tournament::roster::all() {
            assert!(pixbots_build::tables::role(role_of(c.id)).is_some());
        }
        assert_eq!(role_of("luna"), "assassin");
        assert_eq!(archetype_of("hrothgar"), Some("wizard"));
        assert_eq!(scheme_of("dan")[0], {
            let p = &pixbots_build::paint::POTS[pixbots_build::paint::pot_index("cherry").unwrap()];
            [p.rgb[0] as f32 / 255.0, p.rgb[1] as f32 / 255.0, p.rgb[2] as f32 / 255.0]
        });
    }
}
