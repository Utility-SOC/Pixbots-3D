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
    /// Packet-driven weapons (one per weapon mount), or empty for the classic weapon. Built by the app from the enemy's energy flow.
    pub mounts: Vec<crate::weapons::MountSpec>,
    /// Bosses always shed a whole part and roll tiles at the boss rate.
    pub boss: bool,
    /// A Cloak Generator: the enemy cloaks in the open and strikes from hiding (see `World::step_enemy_cloaks`).
    pub cloak: bool,
    /// How big this enemy stands against the standard bot (1.0 for all but bosses, which tower: `enemydesign::boss_scale`).
    pub scale: f32,
    /// Enemy support systems (the enemy side of the tiles the player has): a shield pool as a share of body hit points, a Heal Beacon (share per pulse, seconds
    /// between pulses, radius in metres: it mends every living ally in reach) and a Jammer (radius, strength 0 to 1: it scatters the player's shots).
    pub shield: f32,
    pub heal: Option<(f32, f32, f32)>,
    pub jam: Option<(f32, f32)>,
    /// It carries a Smoke Grenade: hurt below half, it drops a cloud and fights from inside it (G's grunts: "pop smoke and run").
    pub smoke: bool,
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

/// The six difficulty tiers. The four plain ones are G's (`SaveManager.DIFFICULTY_*`: Casual, Normal, Hard, and the top one); "Spicy" is 3D's
/// addition: the same numbers as the plain tier below it, but every enemy tile is one rarity higher (capped at Mythic). With energy deciding
/// damage, that is more power, wider reactors, and better loot from the same kinds of enemy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Difficulty {
    Easy,
    #[default]
    Medium,
    SpicyMedium,
    Hard,
    SpicyHard,
    /// "Why Are You Doing This To Yourself?" There is no spicy version of it: it is already the top.
    WhyAreYou,
}

/// Enemy hit points stop compounding at this wave and grow linearly after it (G `WAVE_HP_KNEE`).
pub const WAVE_HP_KNEE: u32 = 25;

impl Difficulty {
    pub const ALL: [Difficulty; 6] =
        [Difficulty::Easy, Difficulty::Medium, Difficulty::SpicyMedium, Difficulty::Hard, Difficulty::SpicyHard, Difficulty::WhyAreYou];

    pub fn name(self) -> &'static str {
        match self {
            Difficulty::Easy => "Easy",
            Difficulty::Medium => "Medium",
            Difficulty::SpicyMedium => "Spicy Medium",
            Difficulty::Hard => "Hard",
            Difficulty::SpicyHard => "Spicy Hard",
            Difficulty::WhyAreYou => "Why Are You Doing This To Yourself?",
        }
    }

    /// Accepts the six names (spaces, dashes or underscores), G's old names (casual, normal), and 0 to 5.
    pub fn parse(s: &str) -> Option<Difficulty> {
        let k: String = s.to_ascii_lowercase().chars().filter(|c| c.is_ascii_alphanumeric()).collect();
        Some(match k.as_str() {
            "easy" | "casual" | "0" => Difficulty::Easy,
            "medium" | "normal" | "1" => Difficulty::Medium,
            "spicymedium" | "2" => Difficulty::SpicyMedium,
            "hard" | "3" => Difficulty::Hard,
            "spicyhard" | "4" => Difficulty::SpicyHard,
            "why" | "whywouldyou" | "whyareyou" | "whyareyoudoingthistoyourself" | "5" => Difficulty::WhyAreYou,
            _ => return None,
        })
    }

    /// Which of G's four numeric tiers this uses (0 easy, 1 medium, 2 hard, 3 the top one).
    pub fn base(self) -> usize {
        match self {
            Difficulty::Easy => 0,
            Difficulty::Medium | Difficulty::SpicyMedium => 1,
            Difficulty::Hard | Difficulty::SpicyHard => 2,
            Difficulty::WhyAreYou => 3,
        }
    }

    pub fn spicy(self) -> bool {
        matches!(self, Difficulty::SpicyMedium | Difficulty::SpicyHard)
    }

    /// Rarity steps added to every enemy tile (0, or 1 for the spicy tiers). Applied when enemies are built, then capped at Mythic.
    pub fn rarity_bonus(self) -> u8 {
        self.spicy() as u8
    }

    /// Per-wave enemy hit point growth base.
    pub fn hp_growth(self) -> f32 {
        [1.08, 1.14, 1.20, 1.25][self.base()]
    }

    /// Wave enemy-count multiplier.
    pub fn count_mult(self) -> f32 {
        [0.7, 1.0, 1.3, 1.6][self.base()]
    }

    /// Extra lives (not enforced in 3D yet).
    pub fn lives(self) -> u32 {
        [3, 2, 1, 0][self.base()]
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

    /// Enemies in a wave on the game's own curve (`curve_enemies`) at this tier: the tier's multiplier scales it, but never below the wave's floor (`curve_floor`)
    /// and never above the table's cap.
    pub fn curve_in_wave(self, wave: u32) -> usize {
        (((curve_enemies(wave) as f32 * self.count_mult()).round() as usize).max(curve_floor(wave))).clamp(1, MAX_ENEMIES)
    }

    /// Enemies in a wave at this tier (the base 3, 4, 5, ... scaled and rounded, within the table's cap).
    pub fn enemies_in_wave(self, wave: u32) -> usize {
        (((wave + 2) as f32 * self.count_mult()).round() as usize).clamp(1, MAX_ENEMIES)
    }
}

/// A wave-size table as breakpoints `(wave, count)`: linear between them, rounded, held after the last (P4.11: `config/tables/waves.json`). The game's own curve is
/// `[(1, 1), (5, 1), (6, 2), (10, 2), (11, 3), (20, 10)]` and its floor `[(1, 1), (5, 1), (6, 2), (10, 2), (11, 3)]`.
#[derive(Clone, Debug, PartialEq)]
pub struct WaveTables {
    pub curve: Vec<(u32, f32)>,
    pub floor: Vec<(u32, f32)>,
}

/// A breakpoint table at `wave`.
pub fn eval_breakpoints(points: &[(u32, f32)], wave: u32) -> f32 {
    let Some(first) = points.first() else { return 1.0 };
    if wave <= first.0 {
        return first.1;
    }
    for w in points.windows(2) {
        let ((w0, v0), (w1, v1)) = (w[0], w[1]);
        if wave <= w1 {
            return v0 + (wave - w0) as f32 * (v1 - v0) / (w1 - w0).max(1) as f32;
        }
    }
    points.last().map_or(1.0, |p| p.1)
}

static WAVE_TABLES: std::sync::OnceLock<WaveTables> = std::sync::OnceLock::new();

/// Use these wave tables instead of the built-in curve (before the first wave; the first call wins).
pub fn set_wave_tables(t: WaveTables) -> bool {
    WAVE_TABLES.set(t).is_ok()
}

/// The game's wave sizes (the user, 2026-11-25): one enemy up to wave 5, two for waves 6 to 10, then three at wave 11 rising evenly to ten at wave 20, and ten from there on.
pub fn curve_enemies(wave: u32) -> usize {
    if let Some(t) = WAVE_TABLES.get() {
        return (eval_breakpoints(&t.curve, wave).round().max(1.0)) as usize;
    }
    curve_enemies_builtin(wave)
}

/// The built-in curve (what `waves.json` says today).
pub fn curve_enemies_builtin(wave: u32) -> usize {
    match wave {
        0..=1 => 1,
        2..=3 => 2,
        4..=10 => 3,
        11..=19 => 3 + ((wave - 11) as f32 * 7.0 / 9.0).round() as usize,
        _ => 10,
    }
}

/// The fewest enemies a wave may have, whatever the tier: one at wave 1, two for waves 2–3, three from wave 4.
pub fn curve_floor(wave: u32) -> usize {
    if let Some(t) = WAVE_TABLES.get() {
        return (eval_breakpoints(&t.floor, wave).round().max(1.0)) as usize;
    }
    curve_floor_builtin(wave)
}

pub fn curve_floor_builtin(wave: u32) -> usize {
    match wave {
        0..=1 => 1,
        2..=3 => 2,
        _ => 3,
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
    /// The house rule the next wave will have (known between waves: the telegraph).
    pub next_rule: TableRule,
    /// The next wave is an extraction wave (a countdown, then a marker to reach).
    pub next_extraction: bool,
    /// Lives left including the one in play (0 when lives are off), and ticks until the core reboots (0 = running).
    pub lives: u32,
    pub reboot: u32,
    /// The Heal Beacon, if the bot has one: (ticks until it can pulse, ticks between pulses).
    pub heal: Option<(u32, u32)>,
    /// The shield pool, if any: (hit points left, hit points when full).
    pub shield: Option<(u32, u32)>,
    /// The cloak, if any: (on, charge in milliseconds, full charge in milliseconds).
    pub cloak: Option<(bool, u32, u32)>,
    /// The smoke grenade, if any: its charge in thousandths (1000: ready to drop).
    pub smoke: Option<u16>,
    /// A boss template's enemy is alive (the music changes; cosmetic, not hashed).
    pub boss_alive: bool,
    /// A boss is telling its next move: (`boss::Move` index, share of the tell done 0 to 100). Cosmetic.
    pub boss_tell: Option<(u8, u8)>,
    /// The lane a boss's charge will run or is running: from x, z and to x, z on the ground, in centimetres. Cosmetic.
    pub boss_lane: Option<[i32; 4]>,
    /// An enemy jammer is fouling the player's aim, 0 to 100 (cosmetic: the HUD flickers).
    pub jammed: u8,
    /// Heat per part as a percent of the vent threshold (zeros with heat off), and a bit per part that is venting (P3.6).
    pub heat: [u8; 8],
    pub venting: u8,
    /// The drones' standing order (0 follow, 1 guard, 2 attack), when there are drones.
    pub orders: Option<u8>,
    /// Continuous waves: ticks until the next wave starts by itself (Some only while it is counting down; None when waves wait for Enter).
    pub auto_next: Option<u32>,
    /// The next wave waits for a choice on the table (`World::set_pick_hold`): the countdown stands still.
    pub pick_held: bool,
    /// The optional garage exit is on the table (after wave 5, 10, ...).
    pub exit_open: bool,
    /// A tournament match is being fought, and how the last one ended (`Some(true)`: the player won).
    pub in_match: bool,
    pub match_won: Option<bool>,
}

/// Ticks a destroyed core takes to reboot (3 s).
pub const REBOOT_TICKS: u32 = 180;
/// Ticks of protection after a core reboot (2 s).
pub const GRACE_TICKS: u32 = 120;
/// How long a destroyed arm or leg used to take to reboot by itself (20 s). Limbs no longer regrow (2026-11-28); kept for the KPI bench's timing.
pub const LIMB_REBOOT_TICKS: u32 = 1200;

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
        assert_eq!(Difficulty::default(), Difficulty::Medium);
        assert_eq!(Difficulty::WhyAreYou.name(), "Why Are You Doing This To Yourself?");
        // the plain tiers carry G's numbers; spicy ones share their plain tier's numbers
        let at100 = |d: Difficulty| d.wave_hp_multiplier(100);
        for (d, want) in [(Difficulty::Easy, 47.0f32), (Difficulty::Medium, 300.0), (Difficulty::Hard, 1500.0), (Difficulty::WhyAreYou, 5200.0)] {
            assert!((at100(d) / want - 1.0).abs() < 0.05, "{d:?}: {} vs {want}", at100(d));
        }
        assert_eq!(at100(Difficulty::SpicyMedium), at100(Difficulty::Medium));
        assert_eq!(at100(Difficulty::SpicyHard), at100(Difficulty::Hard));
        assert_eq!(Difficulty::Medium.wave_hp_multiplier(1), 1.0);
        assert!(Difficulty::Hard.wave_hp_multiplier(30) > Difficulty::Hard.wave_hp_multiplier(25));
        // Medium reproduces today's wave sizes; the tiers scale them and never exceed the table cap
        for w in 1..40 {
            assert_eq!(Difficulty::Medium.enemies_in_wave(w), enemies_in_wave(w));
            assert_eq!(Difficulty::SpicyMedium.enemies_in_wave(w), Difficulty::Medium.enemies_in_wave(w));
            assert!(Difficulty::WhyAreYou.enemies_in_wave(w) <= MAX_ENEMIES && Difficulty::Easy.enemies_in_wave(w) >= 1);
            assert!(
                Difficulty::Easy.enemies_in_wave(w) <= Difficulty::Medium.enemies_in_wave(w)
                    && Difficulty::Medium.enemies_in_wave(w) <= Difficulty::Hard.enemies_in_wave(w)
                    && Difficulty::Hard.enemies_in_wave(w) <= Difficulty::WhyAreYou.enemies_in_wave(w)
            );
        }
        assert_eq!(Difficulty::ALL.map(|d| d.lives()), [3, 2, 2, 1, 1, 0]);
    }

    #[test]
    fn spicy_means_one_rarity_higher_enemies_and_nothing_else_changes() {
        assert_eq!(Difficulty::ALL.map(|d| d.rarity_bonus()), [0, 0, 1, 0, 1, 0]);
        assert_eq!(Difficulty::ALL.map(|d| d.spicy()), [false, false, true, false, true, false]);
        assert_eq!(Difficulty::ALL.map(|d| d.name()), ["Easy", "Medium", "Spicy Medium", "Hard", "Spicy Hard", "Why Are You Doing This To Yourself?"]);
    }

    #[test]
    fn every_name_parses_and_the_old_ones_still_do() {
        for d in Difficulty::ALL {
            assert_eq!(Difficulty::parse(d.name()), Some(d), "{}", d.name());
            assert_eq!(Difficulty::parse(&(d as usize).to_string()), Some(d));
        }
        assert_eq!(Difficulty::parse("spicy-hard"), Some(Difficulty::SpicyHard));
        assert_eq!(Difficulty::parse("Spicy_Medium"), Some(Difficulty::SpicyMedium));
        assert_eq!(Difficulty::parse("why"), Some(Difficulty::WhyAreYou));
        assert_eq!((Difficulty::parse("casual"), Difficulty::parse("normal")), (Some(Difficulty::Easy), Some(Difficulty::Medium)));
        assert_eq!(Difficulty::parse("nope"), None);
        assert_eq!(Difficulty::parse("spicy"), None, "spicy alone is ambiguous");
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

    #[test]
    fn the_wave_curve_is_one_to_five_two_to_ten_then_three_rising_to_ten_at_twenty() {
        let sizes: Vec<usize> = (1..=24).map(curve_enemies).collect();
        assert_eq!(&sizes[..5], &[1, 2, 2, 3, 3]);
        assert_eq!(&sizes[5..10], &[3, 3, 3, 3, 3]);
        assert_eq!(sizes[10], 3, "wave 11 has three");
        assert_eq!(sizes[19], 10, "wave 20 has ten");
        assert!(sizes[10..20].windows(2).all(|p| p[1] >= p[0]), "it never falls: {sizes:?}");
        assert!(sizes[19..].iter().all(|n| *n == 10), "and it stays at ten");
        // every tier keeps the floors: two from wave 2, three from wave 4
        for d in [Difficulty::Easy, Difficulty::Medium, Difficulty::Hard] {
            for w in 2..=3 {
                assert!(d.curve_in_wave(w) >= 2, "{d:?} wave {w}");
            }
            for w in 4..=40 {
                assert!(d.curve_in_wave(w) >= 3 && d.curve_in_wave(w) <= MAX_ENEMIES, "{d:?} wave {w}");
            }
        }
        assert_eq!(Difficulty::Medium.curve_in_wave(25), 10);
    }

    #[test]
    fn the_breakpoint_tables_reproduce_the_built_in_curve_and_floor_for_every_wave() {
        let curve = [(1, 1.0), (2, 2.0), (3, 2.0), (4, 3.0), (10, 3.0), (11, 3.0), (20, 10.0)];
        let floor = [(1, 1.0), (2, 2.0), (3, 2.0), (4, 3.0)];
        for w in 0..400 {
            assert_eq!(eval_breakpoints(&curve, w).round() as usize, curve_enemies_builtin(w), "curve at wave {w}");
            assert_eq!(eval_breakpoints(&floor, w).round() as usize, curve_floor_builtin(w), "floor at wave {w}");
        }
        assert_eq!(eval_breakpoints(&[], 5), 1.0);
    }
}
