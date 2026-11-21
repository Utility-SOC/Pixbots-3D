//! The run loop: wave survival. The sim owns it (deterministic, replicable), so single-player and later co-op share one code path.
//! Phases: Ready (garage, before wave 1) -> Fighting -> Cleared (garage between waves) -> Fighting ... ; the player's core dying ends
//! the run (GameOver). One button (`BTN_CONFIRM`, Enter) starts the next wave from Ready/Cleared and restarts from GameOver.

use crate::ai::AiParams;
use crate::body::{BodySpec, Muzzle};
use crate::world::Mobility;

pub const MAX_ENEMIES: usize = 12;
const SCORE_PER_KILL: u32 = 100;
const SCORE_PER_WAVE: u32 = 50;

/// A house rule for one wave, announced like a game-night host would. Wave 1 is always played plain.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum TableRule {
    #[default]
    Plain,
    /// Everything breaks faster: all damage is doubled, both ways.
    GlassCannons,
    /// The minis were painted tough: damage you deal is halved.
    Heavyweights,
    /// Everyone is quicker: all bots move 30% faster.
    Sprint,
}

impl TableRule {
    pub const ALL: [TableRule; 4] = [TableRule::Plain, TableRule::GlassCannons, TableRule::Heavyweights, TableRule::Sprint];

    pub fn name(self) -> &'static str {
        match self {
            TableRule::Plain => "",
            TableRule::GlassCannons => "GLASS CANNONS",
            TableRule::Heavyweights => "HEAVYWEIGHTS",
            TableRule::Sprint => "SPRINT",
        }
    }

    pub fn blurb(self) -> &'static str {
        match self {
            TableRule::Plain => "",
            TableRule::GlassCannons => "everything breaks faster",
            TableRule::Heavyweights => "the minis are painted tough",
            TableRule::Sprint => "everyone is quicker",
        }
    }

    /// Multiplier on damage dealt by a shooter on `owner_team` (0 = the player's side).
    pub fn damage_mult(self, owner_team: u8) -> f32 {
        match self {
            TableRule::GlassCannons => 2.0,
            TableRule::Heavyweights if owner_team == 0 => 0.5,
            _ => 1.0,
        }
    }

    pub fn speed_mult(self) -> f32 {
        if self == TableRule::Sprint {
            1.3
        } else {
            1.0
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Ready,
    Fighting,
    Cleared,
    GameOver,
}

/// Everything needed to spawn one kind of enemy (built from a stock build by the app).
#[derive(Clone, Debug)]
pub struct EnemyTemplate {
    pub spec: BodySpec,
    pub muzzles: Vec<Muzzle>,
    pub mobility: Mobility,
    pub ai: AiParams,
    /// The tiles this enemy carries: its loot table when it is destroyed.
    pub kit: Vec<crate::loot::LootTile>,
    /// Bosses always shed a whole part and roll tiles at the boss rate.
    pub boss: bool,
}

#[derive(Clone, Debug)]
pub struct Director {
    pub wave: u32,
    pub phase: Phase,
    pub score: u32,
    pub kills: u32,
    pub templates: Vec<EnemyTemplate>,
    /// When set, every wave has exactly this many enemies (instead of growing).
    pub fixed_enemies: Option<usize>,
    /// The house rule in force for the current wave.
    pub rule: TableRule,
}

impl Default for Director {
    fn default() -> Self {
        Director { wave: 0, phase: Phase::Ready, score: 0, kills: 0, templates: Vec::new(), fixed_enemies: None, rule: TableRule::Plain }
    }
}

/// G's four difficulty tiers (`SaveManager.DIFFICULTY_*`), including the top one's real name.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Difficulty {
    Casual,
    #[default]
    Normal,
    Hard,
    WhyWouldYou,
}

/// Enemy hit points stop compounding at this wave and grow linearly after it (G `WAVE_HP_KNEE`).
pub const WAVE_HP_KNEE: u32 = 25;

impl Difficulty {
    pub const ALL: [Difficulty; 4] = [Difficulty::Casual, Difficulty::Normal, Difficulty::Hard, Difficulty::WhyWouldYou];

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Casual => "Casual",
            Difficulty::Normal => "Normal",
            Difficulty::Hard => "Hard",
            Difficulty::WhyWouldYou => "Why would you do this to yourself?",
        }
    }

    pub fn parse(s: &str) -> Option<Difficulty> {
        Some(match s.to_ascii_lowercase().as_str() {
            "casual" | "0" => Difficulty::Casual,
            "normal" | "1" => Difficulty::Normal,
            "hard" | "2" => Difficulty::Hard,
            "why" | "whywouldyou" | "3" => Difficulty::WhyWouldYou,
            _ => return None,
        })
    }

    /// Per-wave enemy hit point growth base.
    pub fn hp_growth(self) -> f32 {
        [1.08, 1.14, 1.20, 1.25][self as usize]
    }

    /// Wave enemy-count multiplier.
    pub fn count_mult(self) -> f32 {
        [0.7, 1.0, 1.3, 1.6][self as usize]
    }

    /// Extra lives (not enforced in 3D yet).
    pub fn lives(self) -> u32 {
        [3, 2, 1, 0][self as usize]
    }

    /// Enemy hit point multiplier at a wave: compounding to the knee, then linear (G `wave_hp_multiplier`; about 47x, 300x, 1,500x and
    /// 5,200x at wave 100).
    pub fn wave_hp_multiplier(self, wave: u32) -> f32 {
        let g = self.hp_growth();
        let n = wave.saturating_sub(1);
        let mut m = g.powi(n.min(WAVE_HP_KNEE) as i32);
        if n > WAVE_HP_KNEE {
            m *= 1.0 + (g - 1.0) * (n - WAVE_HP_KNEE) as f32;
        }
        m
    }

    /// Enemies in a wave at this tier (the base 3, 4, 5, ... scaled and rounded, within the table's cap).
    pub fn enemies_in_wave(self, wave: u32) -> usize {
        (((wave + 2) as f32 * self.count_mult()).round() as usize).clamp(1, MAX_ENEMIES)
    }
}

/// Enemies in wave `n` (1-based): 3, 4, 5, ... up to the cap.
pub fn enemies_in_wave(n: u32) -> usize {
    ((n + 2) as usize).min(MAX_ENEMIES)
}

/// What a client shows about the run.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct GameView {
    pub wave: u32,
    pub phase: Phase,
    pub score: u32,
    pub enemies_left: u32,
    pub kills: u32,
    pub rule: TableRule,
}

pub fn award_kill(score: u32, wave: u32) -> u32 {
    score + SCORE_PER_KILL * wave.max(1)
}

pub fn award_wave(score: u32, wave: u32) -> u32 {
    score + SCORE_PER_WAVE * wave
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn difficulty_matches_gs_tiers_and_the_wave_100_multipliers() {
        assert_eq!(Difficulty::default(), Difficulty::Normal);
        assert_eq!(Difficulty::WhyWouldYou.name(), "Why would you do this to yourself?");
        let at100: Vec<f32> = Difficulty::ALL.iter().map(|d| d.wave_hp_multiplier(100)).collect();
        for (got, want) in at100.iter().zip([47.0f32, 300.0, 1500.0, 5200.0]) {
            assert!((got / want - 1.0).abs() < 0.05, "{got} vs {want}");
        }
        assert_eq!(Difficulty::Normal.wave_hp_multiplier(1), 1.0);
        assert!(Difficulty::Hard.wave_hp_multiplier(30) > Difficulty::Hard.wave_hp_multiplier(25));
        // Normal reproduces today's wave sizes; the tiers scale them and never exceed the table cap
        for w in 1..40 {
            assert_eq!(Difficulty::Normal.enemies_in_wave(w), enemies_in_wave(w));
            assert!(Difficulty::WhyWouldYou.enemies_in_wave(w) <= MAX_ENEMIES && Difficulty::Casual.enemies_in_wave(w) >= 1);
            assert!(Difficulty::Casual.enemies_in_wave(w) <= Difficulty::Normal.enemies_in_wave(w) && Difficulty::Normal.enemies_in_wave(w) <= Difficulty::WhyWouldYou.enemies_in_wave(w));
        }
        assert_eq!(Difficulty::parse("Why"), Some(Difficulty::WhyWouldYou));
        assert_eq!(Difficulty::parse("nope"), None);
        assert_eq!(Difficulty::ALL.map(|d| d.lives()), [3, 2, 1, 0]);
    }

    #[test]
    fn waves_grow_then_cap() {
        assert_eq!(enemies_in_wave(1), 3);
        assert_eq!(enemies_in_wave(2), 4);
        assert_eq!(enemies_in_wave(50), MAX_ENEMIES);
    }

    #[test]
    fn rules_scale_damage_and_speed_as_announced() {
        assert_eq!(TableRule::Plain.damage_mult(0), 1.0);
        assert_eq!((TableRule::GlassCannons.damage_mult(0), TableRule::GlassCannons.damage_mult(1)), (2.0, 2.0));
        assert_eq!((TableRule::Heavyweights.damage_mult(0), TableRule::Heavyweights.damage_mult(1)), (0.5, 1.0));
        assert!(TableRule::Sprint.speed_mult() > 1.2 && TableRule::Plain.speed_mult() == 1.0);
        assert!(TableRule::ALL.iter().skip(1).all(|r| !r.name().is_empty() && !r.blurb().is_empty()));
    }

    #[test]
    fn later_kills_are_worth_more() {
        assert!(award_kill(0, 3) > award_kill(0, 1));
        assert_eq!(award_wave(0, 2), 100);
    }
}
