//! The director: builds each wave's plan from what it has learned, and learns from each finished wave. All of it runs between waves (the learning
//! budget is under 5 ms per wave); during a fight the sim only follows the plan.

use crate::doctrine::{Doctrine, MAX_CUSTOM};
use crate::model::{ModelUpdate, PlayerModel};
use crate::plan::{SquadPlan, SquadTactic, Tactic, WavePlan, TACTICS};
use crate::pool::Pool;
use crate::telemetry::WaveTelemetry;
use pixbots_dmath::Det as _;
use serde::{Deserialize, Serialize};

/// 2: the player model's style keys became G's element numbers (version 1 keyed by weapon kind, so its style memory is dropped on load).
pub const LEARNED_VERSION: u32 = 2;
/// A learned file bigger than this is refused (a real one is a few kilobytes).
pub const MAX_LEARNED_BYTES: usize = 200_000;
/// Wave size grows by this fraction per point of pressure (pressure is 0..4), so at most +20 percent.
pub const COUNT_PER_PRESSURE: f32 = 0.05;

/// What the director needs to know about the enemy kinds the sim can spawn.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct TemplateInfo {
    pub boss: bool,
}

#[derive(Clone, Debug)]
pub struct WaveContext<'a> {
    pub wave: u32,
    /// The difficulty's enemy count for this wave, and the most the table can hold.
    pub base_count: usize,
    pub max_count: usize,
    pub templates: &'a [TemplateInfo],
    pub seed: u64,
    /// How hard it leans on what has worked against this player (`exploit_for`): 1 takes the pool's weights as they are, less flattens them
    /// toward an even mix, more sharpens them.
    pub exploit: f32,
    /// Breed and field squad genomes (cruel evolution, `genes.rs`); off keeps the plan as it was (the benches).
    pub evolve: bool,
}

/// How hard the director leans on what has worked, by difficulty tier (0 Easy, 1 the Mediums, 2 the Hards, 3 and up the top).
pub fn exploit_for(tier: u8) -> f32 {
    match tier {
        0 => 0.4,
        1 => 1.0,
        2 => 1.3,
        _ => 1.7,
    }
}

/// What the director took from the last wave, for the War Room.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaveReview {
    pub wave: u32,
    pub shifted: bool,
    pub dominance: f32,
    pub pressure: f32,
    /// (template, tactic, this wave's fitness) for each combination that was fielded.
    pub fielded: Vec<(u16, Tactic, f32)>,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Director {
    pub version: u32,
    pub model: PlayerModel,
    pub pool: Pool,
    /// Custom doctrines (imports); the built-in ones are not saved.
    pub custom: Vec<Doctrine>,
    /// The active doctrine by name.
    pub active: String,
    pub waves_seen: u32,
    /// How the player fights, and the lessons it teaches (`profile.rs`): the player's, used by every run and new game.
    pub profile: crate::profile::PlayerProfile,
    /// The squads' evolving genomes (P4.1).
    pub genes: crate::genes::GenePool,
    /// What the bosses have learned (P4.2).
    pub bosses: crate::bosses::BossLearning,
    #[serde(skip)]
    pub last_review: Option<WaveReview>,
    #[serde(skip)]
    pub last_plan: Option<WavePlan>,
}

impl Default for Director {
    fn default() -> Self {
        Self {
            version: LEARNED_VERSION,
            model: PlayerModel::default(),
            pool: Pool::default(),
            custom: Vec::new(),
            active: "Balanced".into(),
            waves_seen: 0,
            profile: crate::profile::PlayerProfile::default(),
            genes: crate::genes::GenePool::default(),
            bosses: crate::bosses::BossLearning::default(),
            last_review: None,
            last_plan: None,
        }
    }
}

struct DirRng(u64);

impl DirRng {
    fn next(&mut self) -> u64 {
        self.0 = self.0.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        z ^ (z >> 31)
    }
    fn f32(&mut self) -> f32 {
        ((self.next() >> 40) as f32) / 16_777_216.0
    }
    fn below(&mut self, n: usize) -> usize {
        ((self.next() >> 32) as usize * n) >> 32
    }
    /// An index chosen in proportion to the weights (all zero falls back to uniform).
    fn weighted(&mut self, w: &[f32]) -> usize {
        let total: f32 = w.iter().sum();
        if total <= 0.0 {
            return self.below(w.len().max(1));
        }
        let mut x = self.f32() * total;
        for (i, v) in w.iter().enumerate() {
            if x < *v {
                return i;
            }
            x -= v;
        }
        w.len() - 1
    }
}

impl Director {
    /// Every doctrine the player can pick: the four built in, then their imports.
    pub fn doctrines(&self) -> Vec<Doctrine> {
        let mut v = Doctrine::builtins();
        v.extend(self.custom.iter().cloned());
        v
    }

    pub fn active_doctrine(&self) -> Doctrine {
        self.doctrines().into_iter().find(|d| d.name == self.active).unwrap_or_default()
    }

    /// Switch doctrine by index into `doctrines()`; false if there is no such one.
    pub fn set_active(&mut self, index: usize) -> bool {
        match self.doctrines().get(index) {
            Some(d) => {
                self.active = d.name.clone();
                true
            }
            None => false,
        }
    }

    /// Import a doctrine (clipboard JSON). Returns its index; refuses when the custom list is full or the name is taken.
    pub fn import_doctrine(&mut self, json: &str) -> Result<usize, String> {
        let d = Doctrine::import(json)?;
        if self.custom.len() >= MAX_CUSTOM {
            return Err(format!("already holding {MAX_CUSTOM} imported doctrines; delete one first"));
        }
        if self.doctrines().iter().any(|x| x.name == d.name) {
            return Err(format!("a doctrine called '{}' already exists", d.name));
        }
        self.custom.push(d);
        Ok(self.doctrines().len() - 1)
    }

    /// Remove an imported doctrine (built-ins stay). If it was active, fall back to Balanced.
    pub fn remove_doctrine(&mut self, index: usize) -> bool {
        let builtin = Doctrine::builtins().len();
        if index < builtin || index - builtin >= self.custom.len() {
            return false;
        }
        let gone = self.custom.remove(index - builtin);
        if self.active == gone.name {
            self.active = "Balanced".into();
        }
        true
    }

    /// Build the plan for the next wave from the model, the pool and the active doctrine. Deterministic in (state, wave, seed).
    pub fn next_wave(&mut self, ctx: &WaveContext) -> WavePlan {
        let doc = self.active_doctrine();
        let eligible: Vec<u16> = ctx.templates.iter().enumerate().filter(|(_, t)| !t.boss).map(|(i, _)| i as u16).collect();
        let mut plan = WavePlan { wave: ctx.wave, squads: Vec::new(), boss: ctx.evolve.then(|| self.bosses.tune()) };
        if eligible.is_empty() || ctx.base_count == 0 {
            self.last_plan = Some(plan.clone());
            return plan;
        }
        let mut rng = DirRng(ctx.seed ^ (ctx.wave as u64).wrapping_mul(0xA24B_AED4_963E_E407) ^ 0x5851_F42D_4C95_7F2D);
        let pressure = self.model.pressure;
        let total = ((ctx.base_count as f32 * doc.count_bias * (1.0 + COUNT_PER_PRESSURE * pressure)).round() as usize).clamp(1, ctx.max_count.max(1));
        let squads = (if total < 5 {
            1
        } else if total < 9 {
            2
        } else {
            3
        })
        .min(doc.max_squads as usize)
        .max(1);
        let tactics: Vec<Tactic> = TACTICS.iter().copied().filter(|t| t.unlock_pressure() <= pressure).collect();
        let tw = doc.effective_weights();
        let explore = (doc.explore + 0.05 * pressure).clamp(0.0, 0.6);
        let base_bearing = (rng.f32() - 0.5) * std::f32::consts::TAU;
        if ctx.evolve && self.genes.genomes.is_empty() {
            let mut r = || rng.f32();
            self.genes.seed(&mut r);
        }
        let mut left = total;
        for k in 0..squads {
            let size = if k + 1 == squads { left } else { (total / squads).max(1).min(left) };
            if size == 0 {
                break;
            }
            left -= size;
            // every candidate (template, tactic) with its weight: what has worked, times the doctrine's pull
            let mut cands: Vec<(u16, Tactic)> = Vec::new();
            let mut weights: Vec<f32> = Vec::new();
            for &t in &eligible {
                for &tac in &tactics {
                    cands.push((t, tac));
                    weights.push(self.pool.weight(t, tac).dpowf(ctx.exploit.clamp(0.0, 3.0)) * tw[tac as usize]);
                }
            }
            let pick = if rng.f32() < explore { rng.below(cands.len()) } else { rng.weighted(&weights) };
            let (template, tactic) = cands[pick];
            let bearing = wrap(base_bearing + k as f32 * std::f32::consts::TAU / squads as f32);
            let spread = match tactic {
                Tactic::Swarm => 16.0 + 2.0 * size as f32,
                Tactic::Pincer => 14.0,
                Tactic::SyncStrike => 10.0,
            };
            let stance = Some(match tactic {
                Tactic::Swarm => match rng.below(10) {
                    0..=5 => SquadTactic::Aggressive,
                    6..=7 => SquadTactic::Cautious,
                    _ => SquadTactic::Defensive,
                },
                Tactic::Pincer => match rng.below(10) {
                    0..=4 => SquadTactic::Cautious,
                    5..=7 => SquadTactic::Aggressive,
                    _ => SquadTactic::Defensive,
                },
                Tactic::SyncStrike => match rng.below(10) {
                    0..=4 => SquadTactic::Defensive,
                    5..=7 => SquadTactic::Cautious,
                    _ => SquadTactic::Aggressive,
                },
            });
            let mut sq = SquadPlan { template, count: size as u8, tactic, stance, bearing, spread, per_bot: Vec::new(), ..Default::default() };
            // an evolved squad comes in where its genome says, at its range, as loose as it says
            if ctx.evolve && !self.genes.genomes.is_empty() {
                let mut r = || rng.f32();
                let g = self.genes.pick(&mut r, ctx.exploit);
                let gn = &self.genes.genomes[g];
                sq.bearing = wrap(gn.bearing + (rng.f32() - 0.5) * 0.3);
                sq.spread *= gn.spread;
                sq.range = gn.range;
                sq.genome = Some(g as u8);
            }
            plan.squads.push(sq);
        }
        self.last_plan = Some(plan.clone());
        plan
    }

    /// Learn from a finished wave.
    pub fn end_wave(&mut self, t: &WaveTelemetry) -> WaveReview {
        let ModelUpdate { shifted, dominance } = self.model.end_wave(t);
        self.profile.observe(t, dominance);
        let fielded = self.pool.learn(t);
        self.bosses.learn(&t.boss_moves);
        // score each fielded genome by its squad's bots (par-normalised like the pool), then breed one generation
        if let Some(plan) = self.last_plan.as_ref() {
            let par = self.pool.par.max(1e-3);
            let mut scored = false;
            for (si, sq) in plan.squads.iter().enumerate() {
                let Some(g) = sq.genome else { continue };
                let bots: Vec<f32> = t.enemies.iter().filter(|e| e.squad as usize == si).map(crate::pool::efficacy).collect();
                if bots.is_empty() {
                    continue;
                }
                let mean = bots.iter().sum::<f32>() / bots.len() as f32;
                self.genes.score(g as usize, 100.0 * mean / par);
                scored = true;
            }
            if scored {
                let mut s = (t.wave as u64).wrapping_mul(0x2545_F491_4F6C_DD1D) ^ self.genes.generation as u64 ^ 0x9E37;
                let mut r = move || {
                    s = s.wrapping_mul(6364136223846793005).wrapping_add(1442695040888963407);
                    ((s >> 40) as f32) / 16_777_216.0
                };
                self.genes.breed(&mut r);
            }
        }
        self.waves_seen += 1;
        for d in self.custom.iter_mut() {
            d.probation = d.probation.saturating_sub(1);
        }
        let r = WaveReview { wave: t.wave, shifted, dominance, pressure: self.model.pressure, fielded };
        self.last_review = Some(r.clone());
        r
    }

    /// One-sentence Trainer summary of what the War Room saw this wave and what it changes next (P2.11).
    pub fn trainer_line(&self, t: &WaveTelemetry) -> String {
        const ELEMS: [&str; 12] = ["kinetic", "kinetic", "fire", "ice", "lightning", "poison", "explosive", "plasma", "beam", "vampire", "nuclear", "kinetic"];
        let top_elem = t.dmg_by_weapon.iter().enumerate().skip(1).max_by(|a, b| a.1.total_cmp(b.1)).filter(|(_, v)| **v > 1.0).map(|(i, _)| ELEMS[i.min(11)]);
        let total_kills: u32 = t.kills_by_weapon.iter().sum();
        let seen = if let Some(el) = top_elem {
            format!("heavy {el} pressure")
        } else if total_kills > 0 {
            format!("{total_kills} kills in {:.0}s", t.ticks as f32 / 60.0)
        } else {
            format!("wave {} cleared", t.wave)
        };
        let adapt = if (self.profile.strafe[0] + self.profile.strafe[1]) > 0.25 {
            "leading your strafes"
        } else if self.profile.retreat_hp > 0.25 {
            "pushing in when you hurt"
        } else if self.model.pressure >= 2.0 {
            "tighter squads and pincers"
        } else {
            "adjusting squad mix"
        };
        format!("WAR ROOM: {seen} -> next wave: {adapt}")
    }

    /// Short lines for the War Room's pressure tab: what the director believes and what it will do about it.
    pub fn forecast(&self) -> Vec<String> {
        let m = &self.model;
        let mut v = Vec::new();
        v.push(format!("PRESSURE {:.1} OF 4", m.pressure));
        v.push(match m.top_style() {
            Some((k, share)) => format!("YOU LEAN ON {} ({:.0} PERCENT)", style_name(k), share * 100.0),
            None => "NOTHING LEARNED YET".to_string(),
        });
        v.push(format!("TIMES YOU SURPRISED IT {}", m.shift_count));
        // in the order it would field them, each with its level against you (the pips: how well the counter has worked on you so far)
        for l in self.profile.ranked().iter().take(3) {
            let lv = self.profile.level_of(l.id) as usize;
            let pips = if lv == 0 { "STILL TESTING".to_string() } else { format!("LEVEL {}{}", "+".repeat(lv), "-".repeat(3 - lv)) };
            v.push(format!("LEARNED: {}", l.noticed));
            v.push(format!("   SO {} ({:.0}% SURE, {pips})", l.answer, l.confidence * 100.0));
        }
        if let Some(best) = self.genes.best() {
            v.push(format!("EVOLVING: GENERATION {}", self.genes.generation));
            v.push(format!("   ITS BEST SQUADS COME {}, {}", best.approach(), best.distance()));
        }
        if let Some(m) = self.bosses.favourite() {
            v.push(format!("BOSSES REMEMBER: THEIR {m} HURTS YOU MOST"));
        }
        let tactics: Vec<&str> = TACTICS.iter().filter(|t| t.unlock_pressure() <= m.pressure).map(|t| t.name()).collect();
        v.push(format!("TACTICS IN USE {}", tactics.join(", ")));
        v.push(if m.pressure >= 1.0 { "TO EASE IT: CHANGE HOW YOU FIGHT".to_string() } else { "IT IS STILL FEELING YOU OUT".to_string() });
        v
    }

    /// Clean everything after loading from a file.
    pub fn sanitize(&mut self) {
        self.model.sanitize();
        self.profile.sanitize();
        self.pool.sanitize();
        self.genes.sanitize();
        self.bosses.sanitize();
        self.custom.truncate(MAX_CUSTOM);
        for d in self.custom.iter_mut() {
            d.sanitize();
            d.builtin = false;
        }
        // names must be unique and must not shadow a built-in
        let mut seen: Vec<String> = Doctrine::builtins().into_iter().map(|d| d.name).collect();
        self.custom.retain(|d| {
            if seen.contains(&d.name) {
                false
            } else {
                seen.push(d.name.clone());
                true
            }
        });
        self.active = self.active.chars().filter(|c| c.is_ascii_graphic() || *c == ' ').take(24).collect();
        if !self.doctrines().iter().any(|d| d.name == self.active) {
            self.active = "Balanced".into();
        }
        self.waves_seen = self.waves_seen.min(1_000_000);
        self.version = LEARNED_VERSION;
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).unwrap_or_default()
    }

    /// Load `learned.json`: size-capped, tolerant of missing fields, and sanitised. A newer version than this build knows is refused (never guessed at).
    pub fn from_json(text: &str) -> Result<Director, String> {
        if text.len() > MAX_LEARNED_BYTES {
            return Err(format!("learned state is {} bytes, the most allowed is {MAX_LEARNED_BYTES}", text.len()));
        }
        let mut d: Director = serde_json::from_str(text).map_err(|e| format!("bad learned state: {e}"))?;
        if d.version > LEARNED_VERSION {
            return Err(format!("learned state is version {}, this build reads up to {LEARNED_VERSION}", d.version));
        }
        if d.version < 2 {
            // version 1 keyed style by weapon kind: keep the pressure, drop the style memory rather than misread it
            let pressure = d.model.pressure;
            d.model = PlayerModel { pressure, ..PlayerModel::default() };
        }
        d.sanitize();
        Ok(d)
    }

    /// `~/.local/share/pixbots3d/learned.json`, or under `$PIXBOTS3D_DATA`. Local only: nothing here is ever uploaded.
    pub fn default_path() -> Option<std::path::PathBuf> {
        if let Some(d) = std::env::var_os("PIXBOTS3D_DATA") {
            return Some(std::path::Path::new(&d).join("learned.json"));
        }
        // (Windows has no HOME: the same folder as the game's other saves)
        let (key, under) = if cfg!(windows) { ("APPDATA", "Pixbots/learned.json") } else { ("HOME", ".local/share/pixbots3d/learned.json") };
        Some(std::path::Path::new(&std::env::var_os(key)?).join(under))
    }

    pub fn save(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(|e| format!("cannot create {}: {e}", dir.display()))?;
        }
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, self.to_json()).map_err(|e| format!("cannot write {}: {e}", tmp.display()))?;
        std::fs::rename(&tmp, path).map_err(|e| format!("cannot finish {}: {e}", path.display()))
    }

    /// Load from `path`; a missing file is a fresh director, a broken one is an error the caller can show (and the file is left alone).
    pub fn load(path: &std::path::Path) -> Result<Director, String> {
        match std::fs::read_to_string(path) {
            Ok(t) => Director::from_json(&t),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(Director::default()),
            Err(e) => Err(format!("cannot read {}: {e}", path.display())),
        }
    }
}

fn wrap(a: f32) -> f32 {
    let t = std::f32::consts::TAU;
    let mut x = a % t;
    if x > std::f32::consts::PI {
        x -= t;
    } else if x < -std::f32::consts::PI {
        x += t;
    }
    x
}

/// G's ten elements by number.
pub fn style_name(k: usize) -> &'static str {
    ["RAW", "FIRE", "ICE", "LIGHTNING", "VORTEX", "POISON", "EXPLOSION", "KINETIC", "PIERCE", "VAMPIRIC"].get(k).copied().unwrap_or("OTHER")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_evolving_director_fields_genomes_scores_them_and_breeds_and_off_changes_nothing() {
        use crate::telemetry::EnemyRecord;
        let ts = [TemplateInfo { boss: false }, TemplateInfo { boss: false }];
        let mut plain = Director::default();
        let before = plain.next_wave(&ctx(4, 6, &ts));
        assert!(before.squads.iter().all(|s| s.genome.is_none() && s.range == 1.0), "off: no genomes");
        assert!(plain.genes.genomes.is_empty());
        let mut d = Director::default();
        for w in 1..=40u32 {
            let plan = d.next_wave(&WaveContext { evolve: true, wave: w, ..ctx(w, 6, &ts) });
            assert!(plan.squads.iter().all(|s| s.genome.is_some()));
            // the player is hurt only by squads that come from behind
            let enemies: Vec<EnemyRecord> = plan
                .squads
                .iter()
                .enumerate()
                .flat_map(|(si, s)| {
                    let dealt = if s.bearing.abs() > 2.0 { 40.0 } else { 2.0 };
                    (0..s.count).map(move |_| EnemyRecord {
                        template: s.template,
                        squad: si as u8,
                        tactic: s.tactic as u8,
                        dealt,
                        alive_ticks: 600,
                        ..Default::default()
                    })
                })
                .collect();
            d.end_wave(&WaveTelemetry { wave: w, enemies, ..Default::default() });
        }
        assert!(d.genes.generation > 3, "it bred: generation {}", d.genes.generation);
        assert_eq!(d.genes.best().unwrap().approach(), "FROM BEHIND YOU");
        assert!(d.forecast().iter().any(|l| l.contains("EVOLVING")));
        // saved and loaded
        let back = Director::from_json(&d.to_json()).unwrap();
        assert_eq!(back.genes, d.genes);
    }

    #[test]
    fn the_forecast_shows_each_counters_level() {
        let mut d = Director::default();
        let h = crate::profile::WaveHabits { range: [500, 60, 20, 10, 0], strafe: [400, 380], still: 200, ..Default::default() };
        for w in 1..=4 {
            d.profile.observe(&WaveTelemetry { wave: w, habits: h.clone(), worst: 0.05, ..Default::default() }, 0.5);
        }
        for w in 0..8 {
            d.profile.fielded = vec!["mirror"];
            d.profile.observe(&WaveTelemetry { wave: 2 + w % 3, habits: h.clone(), worst: 0.6, ..Default::default() }, 0.5);
        }
        let f = d.forecast().join(" | ");
        assert!(f.contains("SLIDE WITH YOU") && f.contains("LEVEL +++"), "{f}");
        assert!(f.contains("STILL TESTING"), "the untried ones say so: {f}");
    }

    use crate::telemetry::EnemyRecord;

    fn templates(n: usize) -> Vec<TemplateInfo> {
        (0..n).map(|_| TemplateInfo { boss: false }).collect()
    }

    fn ctx<'a>(wave: u32, count: usize, t: &'a [TemplateInfo]) -> WaveContext<'a> {
        WaveContext { wave, base_count: count, max_count: 12, templates: t, seed: 7, exploit: 1.0, evolve: false }
    }

    fn wave_result(wave: u32, taken: f32, recs: Vec<EnemyRecord>) -> WaveTelemetry {
        let (mut d, mut k) = ([0.0; crate::telemetry::STYLE_KEYS], [0; crate::telemetry::STYLE_KEYS]);
        d[0] = 200.0;
        k[0] = 5;
        WaveTelemetry { wave, dmg_by_weapon: d, kills_by_weapon: k, taken, player_ehp: 1000.0, enemies: recs, ..Default::default() }
    }

    #[test]
    fn harder_settings_lean_harder_on_what_has_worked() {
        let ts = templates(4);
        let mut d = Director::default();
        // template 2 has proven itself against this player; the rest are poor
        for (t, score) in [(0u16, 40.0f32), (1, 40.0), (2, 300.0), (3, 40.0)] {
            for tac in 0..3u8 {
                d.pool.entries.push(crate::pool::Entry { template: t, tactic: tac, trials: 9, score, last_wave: 1 });
            }
        }
        let share = |exploit: f32| {
            let mut d = d.clone();
            let (mut hit, mut all) = (0u32, 0u32);
            for seed in 0..200u64 {
                let p = d.next_wave(&WaveContext { seed, exploit, ..ctx(3, 1, &ts) });
                hit += p.squads.iter().filter(|q| q.template == 2).count() as u32;
                all += p.squads.len() as u32;
            }
            hit as f32 / all as f32
        };
        let (easy, medium, top) = (share(exploit_for(0)), share(exploit_for(1)), share(exploit_for(3)));
        assert!(easy < medium && medium < top, "easy {easy:.2} medium {medium:.2} top {top:.2}");
        assert!(easy > 0.25 && top < 1.0, "easy still sends it, the top still sometimes tries others: {easy:.2} {top:.2}");
    }

    #[test]
    fn a_plan_has_the_right_size_never_a_boss_and_is_deterministic() {
        let mut ts = templates(4);
        ts[3].boss = true;
        let mut a = Director::default();
        let mut b = Director::default();
        let pa = a.next_wave(&ctx(5, 7, &ts));
        let pb = b.next_wave(&ctx(5, 7, &ts));
        assert_eq!(pa, pb, "same state, wave and seed: same plan");
        assert_eq!(pa.total(), 7);
        assert!(pa.squads.iter().all(|s| s.template < 3 && s.count >= 1));
        assert_ne!(a.next_wave(&WaveContext { seed: 8, ..ctx(5, 7, &ts) }), pa, "a different seed changes it");
        let big = a.next_wave(&ctx(30, 40, &ts));
        assert!(big.total() <= 12, "never more than the table holds: {}", big.total());
        assert!(Director::default().next_wave(&ctx(1, 3, &[])).squads.is_empty(), "no templates, no plan");
    }

    #[test]
    fn tactics_unlock_with_pressure_and_the_doctrine_pulls() {
        let ts = templates(3);
        let mut d = Director::default();
        for w in 1..=40 {
            let p = d.next_wave(&ctx(w, 6, &ts));
            assert!(p.squads.iter().all(|s| s.tactic == Tactic::Swarm), "no pressure, only swarm: {:?}", p.squads);
        }
        d.model.pressure = 3.5;
        d.set_active(3); // alpha strike
        let sync = (1..=60).filter(|w| d.next_wave(&ctx(*w, 6, &ts)).squads.iter().any(|s| s.tactic == Tactic::SyncStrike)).count();
        assert!(sync > 30, "alpha strike at high pressure favours synchronized strikes: {sync}/60");
    }

    #[test]
    fn pressure_makes_waves_a_little_bigger_but_only_a_little() {
        let ts = templates(3);
        let mut calm = Director::default();
        let mut hot = Director::default();
        hot.model.pressure = 4.0;
        let (a, b) = (calm.next_wave(&ctx(10, 10, &ts)).total(), hot.next_wave(&ctx(10, 10, &ts)).total());
        assert_eq!(a, 10);
        assert_eq!(b, 12, "10 x 1.2 capped by the table");
        let (a, b) = (calm.next_wave(&ctx(10, 5, &ts)).total(), hot.next_wave(&ctx(10, 5, &ts)).total());
        assert_eq!((a, b), (5, 6));
    }

    #[test]
    fn it_learns_to_field_what_hurts_this_player() {
        let ts = templates(3);
        let mut d = Director::default();
        d.model.pressure = 0.0;
        // template 1 hurts, the others do not: over many waves the plans should favour template 1
        for w in 1..=12 {
            let recs = vec![
                EnemyRecord { template: 0, tactic: 0, dealt: 0.0, alive_ticks: 600, ..Default::default() },
                EnemyRecord { template: 1, tactic: 0, dealt: 80.0, alive_ticks: 600, ..Default::default() },
                EnemyRecord { template: 2, tactic: 0, dealt: 5.0, alive_ticks: 600, ..Default::default() },
            ];
            d.end_wave(&wave_result(w, 300.0, recs));
            d.model.pressure = 0.0; // keep swarm-only so the comparison is about templates
        }
        let mut count = [0usize; 3];
        for w in 100..300 {
            for s in d.next_wave(&ctx(w, 3, &ts)).squads {
                count[s.template as usize] += s.count as usize;
            }
        }
        assert!(count[1] > count[0] * 2 && count[1] > count[2], "template 1 should dominate: {count:?}");
        assert!(count[0] > 0, "but it keeps exploring: {count:?}");
    }

    #[test]
    fn doctrine_swap_import_and_removal() {
        let mut d = Director::default();
        assert_eq!(d.doctrines().len(), 4);
        assert!(d.set_active(1) && d.active == "Swarmers");
        assert!(!d.set_active(99));
        let json = Doctrine::builtins()[2].export().replace("Flankers", "My flankers");
        let i = d.import_doctrine(&json).unwrap();
        assert_eq!(i, 4);
        assert!(d.import_doctrine(&json).unwrap_err().contains("already exists"));
        assert!(d.set_active(i));
        assert!(!d.remove_doctrine(0), "built-ins cannot be removed");
        assert!(d.remove_doctrine(i));
        assert_eq!(d.active, "Balanced", "removing the active doctrine falls back");
        for n in 0..MAX_CUSTOM {
            d.import_doctrine(&format!(r#"{{"name":"d{n}"}}"#)).unwrap();
        }
        assert!(d.import_doctrine(r#"{"name":"one too many"}"#).unwrap_err().contains("already holding"));
    }

    #[test]
    fn learned_state_round_trips_and_hostile_files_are_refused_or_cleaned() {
        let mut d = Director::default();
        d.end_wave(&wave_result(1, 100.0, vec![EnemyRecord { template: 0, dealt: 20.0, alive_ticks: 300, ..Default::default() }]));
        d.import_doctrine(r#"{"name":"mine","tactic_weight":[2,1,0.5]}"#).unwrap();
        let back = Director::from_json(&d.to_json()).unwrap();
        assert_eq!(back.model, d.model);
        assert_eq!(back.pool, d.pool);
        assert_eq!(back.custom.len(), 1);
        assert!(Director::from_json(&"{".repeat(MAX_LEARNED_BYTES + 1)).unwrap_err().contains("bytes"));
        assert!(Director::from_json("nonsense").is_err());
        assert!(Director::from_json(r#"{"version":99}"#).unwrap_err().contains("version"));
        let old = Director::from_json(r#"{"version":1,"model":{"pressure":2.0,"recent_damage":[5,0,0,0,0,0,0,0,0,0]}}"#).unwrap();
        assert_eq!(
            (old.model.pressure, old.model.recent_damage[0], old.version),
            (2.0, 0.0, LEARNED_VERSION),
            "a version 1 file keeps pressure and drops style"
        );
        let h = Director::from_json(r#"{"active":"\u0007<script>","model":{"pressure":1e30,"scale":-1},"pool":{"entries":[{"template":1,"tactic":77,"score":-5,"trials":4000000000}]},"custom":[{"name":"Balanced"},{"name":"ok"},{"name":"ok"}]}"#).unwrap();
        assert_eq!(h.active, "Balanced", "an unknown active name falls back");
        assert!(h.model.pressure <= 4.0 && h.model.scale == 0.0);
        assert!(h.pool.entries[0].tactic <= 2 && h.pool.entries[0].score >= 0.0 && h.pool.entries[0].trials <= 100_000);
        assert_eq!(h.custom.len(), 1, "a name shadowing a built-in or repeated is dropped: {:?}", h.custom.iter().map(|c| &c.name).collect::<Vec<_>>());
        let missing = Director::load(std::path::Path::new("/nonexistent/pixbots3d/learned.json")).unwrap();
        assert_eq!(missing, Director::default());
    }

    #[test]
    fn saving_is_atomic_and_reloads() {
        let dir = std::env::temp_dir().join(format!("pixbots3d_learned_test_{}", std::process::id()));
        let path = dir.join("a/learned.json");
        let mut d = Director::default();
        d.waves_seen = 12;
        d.save(&path).unwrap();
        assert!(!path.with_extension("json.tmp").exists());
        assert_eq!(Director::load(&path).unwrap().waves_seen, 12);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_wave_of_learning_and_planning_on_a_full_pool_is_far_under_five_milliseconds() {
        let ts = templates(8);
        let mut d = Director::default();
        let recs: Vec<EnemyRecord> = (0..12)
            .map(|i| EnemyRecord { template: (i % 8) as u16, tactic: (i % 3) as u8, dealt: i as f32 * 3.0, alive_ticks: 600, ..Default::default() })
            .collect();
        for w in 0..300 {
            d.end_wave(&wave_result(w, 100.0, recs.clone()));
        }
        d.model.pressure = 3.0;
        let t0 = std::time::Instant::now();
        for w in 0..50 {
            d.end_wave(&wave_result(1000 + w, 100.0, recs.clone()));
            let _ = d.next_wave(&ctx(1000 + w, 12, &ts));
        }
        let per = t0.elapsed().as_secs_f64() * 1000.0 / 50.0;
        println!("learn + plan: {per:.3} ms per wave");
        assert!(per < 5.0, "{per} ms");
    }
}
