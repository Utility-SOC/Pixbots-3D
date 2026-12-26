//! Game feel on the client (the research report `reports/AAA polish for mech arena.md`, top items, 2026-11-26): the reactions that make a hit
//! land. Everything here is cosmetic and client-side: it reads the sim's events (hits, damage dealt, blasts, deaths) and never touches the sim,
//! so replays and the state hash are unchanged. Hit-stop pauses the client's ticking for a few frames; the sim itself only runs later.
//!
//! | cue | numbers (report) |
//! |---|---|
//! | hit flash on the bot that was hit | white, 1 to 0 over 80 ms; held two frames on a kill |
//! | camera shake | trauma 0..1, shake = trauma squared, 3 degrees yaw, pitch and roll at most, 15-25 Hz, decays 1.5 a second |
//! | hit-stop | 4 frames for a kill, 6 for a big part break, 14 for a boss; the longest wins, never the sum |
//! | scorch marks | where blasts went off, kept for the wave (64 at most) |
//! | damage numbers | each bot's damage gathered over 0.5 s, popping 1.2 to 1.0 in 80 ms, rising, gone after a second |
//! | damage taken | an arc at the screen's edge toward the hit for a second, a red edge for 200 ms, a slow pulse below a quarter of the body |

use pixbots_sim::Snapshot;

pub const FLASH_SECONDS: f32 = 0.08;
pub const TRAUMA_DECAY: f32 = 1.5;
/// The most the shake turns the camera (radians) at full trauma, each way.
pub const SHAKE_MAX: f32 = 3.0 * std::f32::consts::PI / 180.0;
pub const HITSTOP_KILL: u32 = 4;
pub const HITSTOP_BREAK: u32 = 6;
pub const HITSTOP_BOSS: u32 = 14;
/// Ticks after one hit-stop before an ordinary kill may start another (so a swarm does not stutter).
const HITSTOP_GAP: u32 = 24;
pub const MAX_SCORCHES: usize = 64;
pub const NUMBER_WINDOW: f32 = 0.5;
pub const NUMBER_LIFE: f32 = 1.0;
pub const HURT_LIFE: f32 = 1.0;

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Scorch {
    pub x: f32,
    pub z: f32,
    pub r: f32,
    pub nuke: bool,
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct DamageNumber {
    pub mech: u8,
    pub pos: [f32; 3],
    pub amount: f32,
    /// Seconds since it opened; it gathers more damage while younger than `NUMBER_WINDOW`.
    pub age: f32,
    /// The hit that finished the bot (drawn bigger, gold).
    pub kill: bool,
}

/// What a wave came to, for the tally when it is cleared (the report, item 14).
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaveTally {
    pub wave: u32,
    pub kills: u32,
    pub damage: f32,
    pub seconds: f32,
    pub score: u32,
    /// Loot picked up, by rarity (Common to Mythic), and each piece's name and rarity, for the reveal.
    pub loot: [u32; 5],
    pub items: Vec<(String, u8)>,
    /// Seconds since the tally opened.
    pub age: f32,
}

/// How long the tally stays up with nothing to reveal (it never holds the game: the breather goes on under it).
pub const TALLY_SECONDS: f32 = 3.6;
/// The crate reveal (the report, item 14: "the reward is an event"): at most this many cards, the best last; one card every `CARD_GAP` s,
/// a longer breath before a Legendary or Mythic, and the cards stay this long after the last.
pub const MAX_CARDS: usize = 6;
pub const CARD_GAP: f32 = 0.3;
pub const BIG_PAUSE: f32 = 0.35;
pub const CARD_HOLD: f32 = 1.4;
/// The reveal has to be over inside the breather between waves (about 5 s): the first card turns as the tally's lines count up.
/// One card of the reveal: its name, rarity, and when it turns over (seconds into the tally).
#[derive(Clone, Debug, PartialEq)]
pub struct Card {
    pub label: String,
    pub rarity: u8,
    pub at: f32,
}

#[derive(Clone, Debug)]
pub struct Feel {
    /// Per bot: the flash (1 at a hit, falling to 0) and frames it is held full.
    flash: Vec<(f32, u8)>,
    pub trauma: f32,
    pub hitstop: u32,
    since_stop: u32,
    pub scorches: Vec<Scorch>,
    pub numbers: Vec<DamageNumber>,
    /// Where the player was hit from: (world bearing from the player, seconds since).
    pub hurt: Vec<(f32, f32)>,
    /// The red edge when hurt, 1 to 0.
    pub hurt_flash: f32,
    /// The player's body left (0..1), for the low-health pulse.
    pub integrity: f32,
    /// Each bot's recoil and lean.
    pub weight: Vec<Weight>,
    wave: u32,
    dead: Vec<bool>,
    /// The shake slider (0 off to 1) and the damage numbers switch.
    pub shake_scale: f32,
    pub numbers_on: bool,
    /// Seconds of play, for the shake's noise.
    pub time: f32,
    /// The wave being fought (gathered as it goes) and the tally of the last one cleared, while it shows.
    running: WaveTally,
    start_tick: u32,
    start_score: u32,
    start_kills: u32,
    cleared: bool,
    pub tally: Option<WaveTally>,
    /// Rarities of reveal cards that just turned over: the game plays their sounds and empties this.
    pub reveal_sounds: Vec<u8>,
    /// The boss on the table: its body left (0..1), the trailing chip (it lags to show the last blows), seconds since it last lost any, its
    /// name, and seconds since it arrived (the intro card).
    pub boss: Option<BossBar>,
    /// What has hurt the player since its last life began: by style (the synergy order, 0 raw to 10 nuclear), by vehicles, by a boss.
    pub hurt_by: [f32; 11],
    pub hurt_by_vehicles: f32,
    pub hurt_by_boss: f32,
    /// The camera's weight (the report, item 18): a spring for the landing dip (offset and speed, metres), the walk's bob, and the last height.
    land: (f32, f32),
    gait: (f32, f32, f32),
    prev_y: f32,
    peak_y: f32,
    player_dead: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct BossBar {
    pub hp: f32,
    pub chip: f32,
    since_hit: f32,
    pub name: &'static str,
    pub age: f32,
    pub mech: usize,
}

/// Boss names, by wave (family-friendly, a little silly, a hint of the corporate world they come from).
pub const BOSS_NAMES: [&str; 10] = [
    "BRASS KNUCKLES",
    "LORD CLATTERWORTH",
    "THE AUDITOR",
    "MOTHER OF BOLTS",
    "HEAVY METAL HENRY",
    "THE REPO MAN",
    "GRANDMASTER GEAR",
    "SIR LOINS OF STEEL",
    "THE QUARTERLY REVIEW",
    "BIG BERTHA BOLTWOOD",
];

/// How long the boss's intro card shows.
pub const BOSS_CARD_SECONDS: f32 = 3.0;

/// How one bot carries its weight: the kick of its guns, and its lean into a turn and a run. Drawing only.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Weight {
    pub recoil: f32,
    /// Sideways and forward (radians).
    pub lean: (f32, f32),
    yaw: Option<f32>,
}

impl Weight {
    /// The steepest lean (radians).
    const MOST: f32 = 0.11;

    /// One sim tick: whether it fired, its heading and its speed over the ground.
    pub fn step(&mut self, fired: bool, yaw: f32, vel: [f32; 2]) {
        self.recoil = if fired { 1.0 } else { self.recoil * 0.84 };
        let was = self.yaw.replace(yaw).unwrap_or(yaw);
        let turn = (yaw - was + std::f32::consts::PI).rem_euclid(std::f32::consts::TAU) - std::f32::consts::PI;
        let ahead = vel[0] * yaw.sin() - vel[1] * yaw.cos();
        let want = ((-turn * ahead * 0.09).clamp(-Self::MOST, Self::MOST), (-ahead * 0.0022).clamp(-Self::MOST, Self::MOST));
        self.lean.0 += (want.0 - self.lean.0) * 0.12;
        self.lean.1 += (want.1 - self.lean.1) * 0.12;
    }
}

impl Default for Feel {
    fn default() -> Self {
        Feel {
            weight: Vec::new(),
            flash: Vec::new(),
            trauma: 0.0,
            hitstop: 0,
            since_stop: HITSTOP_GAP,
            scorches: Vec::new(),
            numbers: Vec::new(),
            hurt: Vec::new(),
            hurt_flash: 0.0,
            integrity: 1.0,
            wave: 0,
            dead: Vec::new(),
            shake_scale: 1.0,
            numbers_on: true,
            time: 0.0,
            running: WaveTally::default(),
            start_tick: 0,
            start_score: 0,
            start_kills: 0,
            cleared: false,
            tally: None,
            reveal_sounds: Vec::new(),
            boss: None,
            hurt_by: [0.0; 11],
            hurt_by_vehicles: 0.0,
            hurt_by_boss: 0.0,
            land: (0.0, 0.0),
            gait: (0.0, 0.0, 1.0),
            prev_y: 0.0,
            peak_y: 0.0,
            player_dead: false,
        }
    }
}

impl Feel {
    /// The shake slider (0..1) and whether damage numbers show.
    pub fn with(shake_scale: f32, numbers_on: bool) -> Feel {
        Feel { shake_scale, numbers_on, ..Default::default() }
    }

    /// The flash of bot `i` now (0..1). The player's own bot never flashes (under steady fire it would stay white and hide itself; the red
    /// edge tells the player it is hit).
    pub fn flash_of(&self, i: usize) -> f32 {
        if i == 0 {
            return 0.0;
        }
        self.flash.get(i).map_or(0.0, |f| if f.1 > 0 { 1.0 } else { f.0 })
    }

    fn add_trauma(&mut self, t: f32) {
        self.trauma = (self.trauma + t).min(1.0);
    }

    /// One sim tick's events.
    pub fn ingest(&mut self, snap: &Snapshot, boss_ids: &[bool]) {
        let n = snap.mechs.len();
        if self.flash.len() != n {
            self.flash.resize(n, (0.0, 0));
            self.dead.resize(n, false);
        }
        self.weight.resize(n, Weight::default());
        for (i, m) in snap.mechs.iter().enumerate() {
            self.weight[i].step(snap.fired.iter().any(|f| f.owner as usize == i), m.leg_yaw, m.vel);
        }
        if snap.game.wave != self.wave {
            // a new wave: the table is swept
            self.wave = snap.game.wave;
            self.scorches.clear();
            self.numbers.clear();
            for d in self.dead.iter_mut() {
                *d = false;
            }
            self.running = WaveTally { wave: snap.game.wave, ..Default::default() };
            self.start_tick = snap.tick;
            self.start_score = snap.game.score;
            self.start_kills = snap.game.kills;
            self.cleared = false;
            self.tally = None;
        }
        // the wave's running totals, and the tally the moment it is cleared
        for (m, amount, _) in &snap.dealt {
            if *m != 0 {
                self.running.damage += amount;
            }
        }
        for d in &snap.picked {
            self.running.loot[d.rarity().min(4) as usize] += 1;
            self.running.items.push((d.label().to_uppercase(), d.rarity().min(4)));
        }
        let phase_cleared = snap.game.phase == pixbots_sim::Phase::Cleared;
        if phase_cleared && !self.cleared && snap.game.wave > 0 {
            let mut t = self.running.clone();
            t.kills = snap.game.kills.saturating_sub(self.start_kills);
            t.score = snap.game.score.saturating_sub(self.start_score);
            t.seconds = snap.tick.saturating_sub(self.start_tick) as f32 / pixbots_sim::TICK_HZ as f32;
            t.age = 0.0;
            self.tally = Some(t);
        }
        self.cleared = phase_cleared;
        // what hurt the player (for the death screen), counted from its last life
        let dead_now = snap.mechs.first().is_some_and(|m| m.dead);
        if !dead_now && self.player_dead {
            self.hurt_by = [0.0; 11];
            self.hurt_by_vehicles = 0.0;
            self.hurt_by_boss = 0.0;
        }
        self.player_dead = dead_now;
        for (who, style, amount) in &snap.taken {
            let w = *who as usize;
            if *who >= pixbots_sim::world::FRIENDLY_VEHICLE {
                self.hurt_by_vehicles += amount;
            } else if boss_ids.get(w).copied().unwrap_or(false) {
                self.hurt_by_boss += amount;
            } else {
                self.hurt_by[(*style as usize).min(10)] += amount;
            }
        }
        // the camera's weight: the walk's bob, and a dip when the bot lands from a jump
        if let Some(m) = snap.mechs.first() {
            self.gait = (m.gait_phase, m.gait_amp, m.s());
            let y = m.pos[1];
            self.peak_y = if y > 1.0 { self.peak_y.max(y) } else { self.peak_y };
            if self.prev_y > 1.0 && y <= 1.0 {
                let drop = (self.peak_y / 40.0).clamp(0.25, 1.0);
                self.land.1 -= 9.0 * drop * m.s().sqrt();
                self.peak_y = 0.0;
            }
            self.prev_y = y;
        }
        // the boss: the biggest enemy standing (bosses tower over the rest)
        let boss = snap
            .mechs
            .iter()
            .enumerate()
            .skip(1)
            .filter(|(i, m)| !m.dead && m.team != 0 && boss_ids.get(*i).copied().unwrap_or(false))
            .max_by(|a, b| a.1.s().total_cmp(&b.1.s()));
        match (boss, self.boss.as_mut()) {
            (Some((i, m)), Some(b)) if b.mech == i => {
                if m.integrity < b.hp - 1e-4 {
                    b.since_hit = 0.0;
                }
                b.hp = m.integrity;
            }
            (Some((i, m)), _) => {
                let name = BOSS_NAMES[(snap.game.wave / 10) as usize % BOSS_NAMES.len()];
                self.boss = Some(BossBar { hp: m.integrity, chip: m.integrity, since_hit: 0.0, name, age: 0.0, mech: i });
            }
            (None, _) => self.boss = None,
        }
        self.since_stop = self.since_stop.saturating_add(1);
        let me = snap.mechs.first().map(|m| m.pos).unwrap_or([0.0; 3]);
        self.integrity = snap.mechs.first().map_or(1.0, |m| m.integrity);
        let mut hurt_now = 0.0f32;
        for h in &snap.hits {
            let i = h.mech as usize;
            if let Some(f) = self.flash.get_mut(i) {
                f.0 = 1.0;
            }
            if i == 0 {
                hurt_now = (hurt_now + 0.12).min(0.3);
                self.hurt_flash = 1.0;
                let bearing = (h.pos[0] - me[0]).atan2(h.pos[2] - me[2]);
                if self.hurt.iter().all(|(b, a)| *a > 0.15 || (b - bearing).abs() > 0.4) {
                    self.hurt.push((bearing, 0.0));
                }
            }
        }
        self.add_trauma(hurt_now);
        // damage numbers: each bot's damage gathers into one number for half a second
        if self.numbers_on {
            for (m, amount, pos) in &snap.dealt {
                if *m == 0 {
                    continue;
                }
                match self.numbers.iter_mut().find(|d| d.mech == *m && d.age < NUMBER_WINDOW) {
                    Some(d) => {
                        d.amount += amount;
                        d.pos = *pos;
                    }
                    None => self.numbers.push(DamageNumber { mech: *m, pos: *pos, amount: *amount, age: 0.0, kill: false }),
                }
            }
        }
        // deaths: a held flash, the kill on the number, and hit-stop
        let mut stop = 0;
        for (i, m) in snap.mechs.iter().enumerate().skip(1) {
            if m.dead && !self.dead[i] {
                self.dead[i] = true;
                if let Some(f) = self.flash.get_mut(i) {
                    *f = (1.0, 2);
                }
                if let Some(d) = self.numbers.iter_mut().rev().find(|d| d.mech as usize == i) {
                    d.kill = true;
                }
                let boss = boss_ids.get(i).copied().unwrap_or(false);
                if boss {
                    stop = stop.max(HITSTOP_BOSS);
                    self.add_trauma(0.6);
                } else if m.kind != pixbots_sim::terrain::SWARM_KIND && self.since_stop >= HITSTOP_GAP {
                    stop = stop.max(HITSTOP_KILL);
                }
            } else if !m.dead && self.dead[i] {
                self.dead[i] = false; // a new bot in the slot
            }
        }
        // a big piece falling off an enemy
        let mut broke = vec![0u32; n];
        for d in &snap.detached {
            if let Some(b) = broke.get_mut(d.mech as usize) {
                *b += 1;
            }
        }
        if broke.iter().skip(1).any(|b| *b >= 6) && self.since_stop >= HITSTOP_GAP {
            stop = stop.max(HITSTOP_BREAK);
        }
        if stop > 0 {
            self.hitstop = self.hitstop.max(stop);
            self.since_stop = 0;
        }
        // a battery firing close by jars the camera, gun by gun
        for &(from, _, age, _, _) in &snap.shells {
            if (0.0..1.0 / pixbots_sim::TICK_HZ as f32).contains(&age) && (from[0] - me[0]).hypot(from[2] - me[2]) < 90.0 {
                self.add_trauma(0.32);
            }
        }
        // blasts: the camera feels the near ones, and each leaves a scorch
        for b in &snap.blasts {
            let nuke = b.kind == pixbots_sim::WeaponKind::Nuclear;
            let d = ((b.pos[0] - me[0]).powi(2) + (b.pos[2] - me[2]).powi(2)).sqrt();
            let reach = b.radius * 3.0;
            if d < reach {
                let k = if nuke { 0.8 } else { 0.4 };
                self.add_trauma(k * b.radius / (b.radius + d) * (1.0 - d / reach));
            }
            if b.pos[1] < 30.0 {
                self.scorches.push(Scorch { x: b.pos[0], z: b.pos[2], r: b.radius * if nuke { 0.35 } else { 0.55 }, nuke });
                if self.scorches.len() > MAX_SCORCHES {
                    self.scorches.remove(0);
                }
            }
        }
    }

    /// Time passes (a frame of `dt` seconds).
    pub fn frame(&mut self, dt: f32) {
        self.time += dt;
        for f in self.flash.iter_mut() {
            if f.1 > 0 {
                f.1 -= 1;
            } else {
                f.0 = (f.0 - dt / FLASH_SECONDS).max(0.0);
            }
        }
        self.trauma = (self.trauma - TRAUMA_DECAY * dt).max(0.0);
        self.hurt_flash = (self.hurt_flash - dt / 0.2).max(0.0);
        for h in self.hurt.iter_mut() {
            h.1 += dt;
        }
        self.hurt.retain(|h| h.1 < HURT_LIFE);
        for d in self.numbers.iter_mut() {
            d.age += dt;
        }
        self.numbers.retain(|d| d.age < NUMBER_LIFE);
        // the landing spring: about 14 rad/s, critically damped, so a dip settles in about a third of a second
        let w = 14.0;
        let acc = -w * w * self.land.0 - 2.0 * w * self.land.1;
        self.land.1 += acc * dt;
        self.land.0 += self.land.1 * dt;
        if let Some(b) = self.boss.as_mut() {
            b.age += dt;
            b.since_hit += dt;
            // the chip holds for half a second after a blow, then slides down to the bar
            if b.since_hit > 0.5 {
                b.chip = (b.chip - dt * 0.35).max(b.hp);
            }
            b.chip = b.chip.max(b.hp);
        }
        self.frame_tally(dt);
    }

    /// A piece of loot counted into the running wave as if picked up (scripted runs use it to show the reveal).
    pub fn note_item(&mut self, label: &str, rarity: u8) {
        self.running.loot[rarity.min(4) as usize] += 1;
        self.running.items.push((label.to_uppercase(), rarity.min(4)));
    }

    /// The tally's clock: each reveal card that turns over now queues its sound (main.rs plays them), and the tally goes when it is done.
    pub fn frame_tally(&mut self, dt: f32) {
        if let Some(t) = self.tally.as_mut() {
            let before = t.age;
            t.age += dt;
            self.reveal_sounds.extend(t.cards().iter().filter(|c| c.at > before && c.at <= t.age).map(|c| c.rarity));
            if t.age > t.duration() {
                self.tally = None;
            }
        }
    }

    /// The camera's shake now: (yaw, pitch, roll) in radians. Smooth noise at 15-25 Hz, scaled by trauma squared and the slider.
    pub fn shake(&self) -> (f32, f32, f32) {
        let s = self.trauma * self.trauma * self.shake_scale * SHAKE_MAX;
        if s <= 0.0 {
            return (0.0, 0.0, 0.0);
        }
        let t = self.time * std::f32::consts::TAU;
        let n = |a: f32, b: f32, p: f32| 0.6 * (t * a + p).sin() + 0.4 * (t * b + p * 1.7).sin();
        (s * n(17.0, 23.0, 0.3), s * n(19.0, 15.0, 1.9), s * n(21.0, 16.0, 4.1))
    }

    /// A damage number's look now: (rise in metres, scale, alpha).
    pub fn number_look(d: &DamageNumber) -> (f32, f32, f32) {
        let pop = if d.age < 0.08 { 1.2 - 0.2 * d.age / 0.08 } else { 1.0 };
        let rise = 8.0 * (d.age / NUMBER_LIFE).min(1.0);
        let alpha = if d.age > NUMBER_LIFE * 0.6 { 1.0 - (d.age - NUMBER_LIFE * 0.6) / (NUMBER_LIFE * 0.4) } else { 1.0 };
        (rise, pop * if d.kill { 1.5 } else { 1.0 }, alpha.clamp(0.0, 1.0))
    }

    /// How far the camera sits below where it would (metres, positive is down): the landing dip and a small bob with each step.
    pub fn bob(&self) -> f32 {
        let (phase, amp, s) = self.gait;
        let step = 0.35 * s * amp.clamp(0.0, 1.0) * (1.0 - (2.0 * phase).cos()) * 0.5;
        (-self.land.0).max(-2.0 * s).min(4.0 * s) + step
    }

    /// What hurt the player most, as up to four parts: (label, share 0..1), largest first.
    pub fn hurt_report(&self) -> Vec<(String, f32)> {
        const NAMES: [&str; 11] = ["RAW", "FIRE", "ICE", "LIGHTNING", "VORTEX", "POISON", "EXPLOSION", "KINETIC", "PIERCE", "VAMPIRIC", "NUCLEAR"];
        let mut parts: Vec<(String, f32)> = NAMES.iter().zip(self.hurt_by.iter()).filter(|(_, v)| **v > 0.0).map(|(n, v)| (n.to_string(), *v)).collect();
        if self.hurt_by_vehicles > 0.0 {
            parts.push(("VEHICLES".to_string(), self.hurt_by_vehicles));
        }
        if self.hurt_by_boss > 0.0 {
            parts.push(("THE BOSS".to_string(), self.hurt_by_boss));
        }
        let total: f32 = parts.iter().map(|p| p.1).sum();
        if total <= 0.0 {
            return Vec::new();
        }
        parts.sort_by(|a, b| b.1.total_cmp(&a.1));
        parts.truncate(4);
        parts.into_iter().map(|(n, v)| (n, v / total)).collect()
    }

    /// The low-health pulse (0..1, at 1 Hz below a quarter of the body).
    pub fn low_pulse(&self) -> f32 {
        if self.integrity < 0.25 && self.integrity > 0.0 {
            0.5 + 0.5 * (self.time * std::f32::consts::TAU).sin()
        } else {
            0.0
        }
    }
}

impl WaveTally {
    /// When the loot line comes in (after the four counted lines).
    fn loot_at() -> f32 {
        0.3 + 4.0 * 0.25
    }

    /// The reveal's cards, commonest first and the best last. With more than `MAX_CARDS` pieces, the commonest are folded into one card
    /// ("+ 7 MORE") so the best still get their moment.
    pub fn cards(&self) -> Vec<Card> {
        let mut items = self.items.clone();
        items.sort_by_key(|(_, r)| *r);
        let mut shown: Vec<(String, u8)> = Vec::new();
        if items.len() > MAX_CARDS {
            let folded = items.len() - (MAX_CARDS - 1);
            shown.push((format!("+ {folded} MORE"), items[folded - 1].1));
            shown.extend(items.into_iter().skip(folded));
        } else {
            shown = items;
        }
        let mut at = 1.0;
        let mut out = Vec::new();
        let mut prev: Option<u8> = None;
        for (label, rarity) in shown {
            if let Some(p) = prev {
                // a breath only as the tier steps up to Legendary or Mythic, not before every big card
                at += CARD_GAP + if rarity >= 3 && rarity > p { BIG_PAUSE } else { 0.0 };
            }
            prev = Some(rarity);
            out.push(Card { label, rarity, at });
        }
        out
    }

    /// How long the tally stays: longer when there is something to reveal.
    pub fn duration(&self) -> f32 {
        self.cards().last().map_or(TALLY_SECONDS, |c| (c.at + CARD_HOLD).max(TALLY_SECONDS))
    }

    /// Every card with how it looks now: (label, rarity, how far turned over 0..1 (0: not yet dealt), the flash of its arrival 1..0, fade).
    /// All of them, dealt or not, so the row is laid out for its final size from the start and no card slides.
    pub fn shown_cards(&self) -> Vec<(String, u8, f32, f32, f32)> {
        let fade = ((self.duration() - self.age) / 0.5).clamp(0.0, 1.0);
        self.cards()
            .into_iter()
            .map(|c| {
                let turn = ((self.age - (c.at - 0.25)) / 0.25).clamp(0.0, 1.0);
                let arrived = if self.age >= c.at { 1.0 } else { 0.0 };
                let flash = (1.0 - (self.age - c.at) / if c.rarity >= 3 { 0.6 } else { 0.3 }).clamp(0.0, 1.0) * arrived;
                (c.label, c.rarity, turn, flash, fade)
            })
            .collect()
    }

    /// The lines to show now: (label, value so far, colour, alpha). Each line comes in 0.25 s after the one before and counts up over 0.5 s; the
    /// whole panel fades in its last half second.
    pub fn lines(&self) -> Vec<(String, String, [f32; 3], f32)> {
        let rows: Vec<(&str, f32, String, [f32; 3])> = vec![
            ("KILLS", self.kills as f32, String::new(), [1.0, 1.0, 1.0]),
            ("DAMAGE", self.damage, String::new(), [1.0, 0.85, 0.5]),
            ("TIME", self.seconds, " S".to_string(), [0.75, 0.85, 1.0]),
            ("SCORE", self.score as f32, String::new(), [1.0, 0.9, 0.3]),
        ];
        let fade = ((self.duration() - self.age) / 0.5).clamp(0.0, 1.0);
        let mut out = Vec::new();
        for (k, (label, v, unit, col)) in rows.iter().enumerate() {
            let start = 0.3 + k as f32 * 0.25;
            if self.age < start {
                break;
            }
            let f = ((self.age - start) / 0.5).clamp(0.0, 1.0);
            let shown = v * (1.0 - (1.0 - f) * (1.0 - f));
            let text = if *label == "TIME" { format!("{shown:.0}{unit}") } else { short(shown) };
            out.push((label.to_string(), text, *col, fade * ((self.age - start) / 0.15).clamp(0.0, 1.0)));
        }
        // the loot line only when there are no cards to show it (the reveal does it better)
        let loot_at = Self::loot_at();
        if self.age >= loot_at && self.items.is_empty() && self.loot.iter().any(|n| *n > 0) {
            let names = ["COMMON", "UNCOMMON", "RARE", "LEGENDARY", "MYTHIC"];
            let best = (0..5).rev().find(|r| self.loot[*r] > 0).unwrap_or(0);
            let text = (0..5).filter(|r| self.loot[*r] > 0).map(|r| format!("{} {}", self.loot[r], names[r])).collect::<Vec<_>>().join("  ");
            out.push(("LOOT".to_string(), text, crate::hud::rarity_rgb(best as u8), fade * ((self.age - loot_at) / 0.15).clamp(0.0, 1.0)));
        }
        out
    }
}

/// A short number: 1234 is "1234", 12345 is "12.3K", 1234567 is "1.2M".
pub fn short(n: f32) -> String {
    let n = n.max(0.0);
    if n >= 1.0e6 {
        format!("{:.1}M", n / 1.0e6)
    } else if n >= 1.0e4 {
        format!("{:.1}K", n / 1.0e3)
    } else {
        format!("{:.0}", n.max(1.0))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bot_kicks_when_it_fires_leans_into_a_run_and_stands_up_again() {
        let mut w = Weight::default();
        w.step(true, 0.0, [0.0, -40.0]);
        assert_eq!(w.recoil, 1.0);
        for _ in 0..60 {
            w.step(false, 0.0, [0.0, -40.0]);
        }
        assert!(w.recoil < 0.01 && w.lean.1 < -0.05 && w.lean.0.abs() < 1e-3, "{w:?}");
        for k in 0..60 {
            w.step(false, k as f32 * 0.03, [40.0 * (k as f32 * 0.03).sin(), -40.0 * (k as f32 * 0.03).cos()]);
        }
        assert!(w.lean.0 < -0.05 && w.lean.0 >= -Weight::MOST, "{w:?}");
        for _ in 0..90 {
            w.step(false, 1.77, [0.0; 2]);
        }
        assert!(w.lean.0.abs() < 1e-3 && w.lean.1.abs() < 1e-3, "{w:?}");
    }

    #[test]
    fn shake_follows_trauma_squared_and_decays() {
        let mut f = Feel::default();
        assert_eq!(f.shake(), (0.0, 0.0, 0.0));
        f.trauma = 1.0;
        let mut biggest: f32 = 0.0;
        for k in 0..200 {
            f.time = k as f32 / 600.0;
            let (y, p, r) = f.shake();
            biggest = biggest.max(y.abs()).max(p.abs()).max(r.abs());
        }
        assert!(biggest <= SHAKE_MAX * 1.001 && biggest > SHAKE_MAX * 0.5, "{biggest}");
        f.trauma = 0.5;
        f.time = 0.01;
        let half = f.shake();
        f.trauma = 1.0;
        let full = f.shake();
        assert!((half.0 * 4.0 - full.0).abs() < 1e-5, "squared");
        f.frame(1.0);
        assert!((f.trauma - (1.0 - TRAUMA_DECAY).max(0.0)).abs() < 1e-5);
        f.shake_scale = 0.0;
        f.trauma = 1.0;
        assert_eq!(f.shake(), (0.0, 0.0, 0.0), "the slider turns it off");
    }

    #[test]
    fn a_landing_dips_the_camera_and_it_settles() {
        let mut f = Feel::default();
        f.land.1 = -9.0;
        f.frame(1.0 / 60.0);
        let mut deepest: f32 = 0.0;
        for _ in 0..60 {
            f.frame(1.0 / 60.0);
            deepest = deepest.max(f.bob());
        }
        assert!(deepest > 0.1, "it dips: {deepest}");
        assert!(f.bob().abs() < 0.05, "and settles within a second: {}", f.bob());
    }

    #[test]
    fn the_hurt_report_names_what_hurt_most() {
        let mut f = Feel::default();
        f.hurt_by[1] = 60.0;
        f.hurt_by[7] = 20.0;
        f.hurt_by_vehicles = 20.0;
        let r = f.hurt_report();
        assert_eq!(r[0].0, "FIRE");
        assert!((r[0].1 - 0.6).abs() < 1e-5 && r.len() == 3);
    }

    #[test]
    fn the_tally_counts_up_line_by_line_then_goes() {
        let t = WaveTally { wave: 3, kills: 12, damage: 5400.0, seconds: 41.0, score: 900, loot: [2, 0, 1, 0, 0], items: Vec::new(), age: 0.0 };
        assert!(t.lines().is_empty(), "nothing in the first moment");
        let mid = WaveTally { age: 0.6, ..t.clone() };
        assert_eq!(mid.lines().len(), 2, "lines come in one after another");
        let done = WaveTally { age: 2.5, ..t.clone() };
        let l = done.lines();
        assert_eq!(l.len(), 5);
        assert_eq!(l[0].1, "12");
        assert!(l[4].1.contains("2 COMMON") && l[4].1.contains("1 RARE"));
        let gone = WaveTally { age: TALLY_SECONDS, ..t };
        assert!(gone.lines().iter().all(|l| l.3 <= 0.0001), "it fades out");
    }

    #[test]
    fn the_reveal_turns_the_best_over_last_with_a_breath_before_it() {
        let item = |n: &str, r: u8| (n.to_string(), r);
        let t = WaveTally { items: vec![item("LEGENDARY AMPLIFIER", 3), item("COMMON CONDUIT", 0), item("RARE PRISM", 2)], ..Default::default() };
        let c = t.cards();
        assert_eq!(c.iter().map(|c| c.rarity).collect::<Vec<_>>(), vec![0, 2, 3], "commonest first, best last");
        assert!((c[1].at - c[0].at - CARD_GAP).abs() < 1e-4);
        assert!((c[2].at - c[1].at - CARD_GAP - BIG_PAUSE).abs() < 1e-4, "a breath before the legendary");
        assert!(t.duration() >= c[2].at + CARD_HOLD - 1e-4, "the tally stays until the last card has been seen");
        // the sounds: one per card, as each turns over
        let mut f = Feel::default();
        f.tally = Some(t.clone());
        let mut heard = Vec::new();
        for _ in 0..400 {
            f.frame_tally(0.02);
            heard.append(&mut f.reveal_sounds);
        }
        assert_eq!(heard, vec![0, 2, 3]);
        assert!(f.tally.is_none(), "and then it goes");
    }

    #[test]
    fn even_the_biggest_reveal_is_over_inside_the_breather() {
        let items: Vec<(String, u8)> = (0..12).map(|k| (format!("ITEM {k}"), (k % 5) as u8)).collect();
        let t = WaveTally { items, ..Default::default() };
        let last = t.cards().last().unwrap().at;
        assert!(last <= 3.6, "the best card turns at {last} s");
        assert!(t.duration() <= 5.0, "and the tally is gone by {} s", t.duration());
    }

    #[test]
    fn a_big_haul_folds_the_commonest_into_one_card() {
        let items: Vec<(String, u8)> = (0..9).map(|k| (format!("ITEM {k}"), if k == 8 { 4 } else { 0 })).collect();
        let t = WaveTally { items, ..Default::default() };
        let c = t.cards();
        assert_eq!(c.len(), MAX_CARDS);
        assert_eq!(c[0].label, "+ 4 MORE");
        assert_eq!(c.last().unwrap().rarity, 4, "the mythic still gets the last card");
    }

    #[test]
    fn short_numbers_read_at_a_glance() {
        assert_eq!(short(37.4), "37");
        assert_eq!(short(12_345.0), "12.3K");
        assert_eq!(short(2_500_000.0), "2.5M");
    }

    #[test]
    fn a_number_pops_rises_and_fades_and_a_kill_is_bigger() {
        let mut d = DamageNumber { mech: 1, pos: [0.0; 3], amount: 10.0, age: 0.0, kill: false };
        let (_, s0, a0) = Feel::number_look(&d);
        d.age = 0.5;
        let (r1, s1, _) = Feel::number_look(&d);
        d.age = 0.99;
        let (_, _, a2) = Feel::number_look(&d);
        assert!(s0 > s1 && a0 == 1.0 && a2 < 0.1 && r1 > 0.0);
        d.kill = true;
        assert!(Feel::number_look(&d).1 > s1);
    }
}
