//! A wave as data. The sim spawns from a `WavePlan` instead of rolling squads itself, so the same plan and seed always give the same wave, a replay
//! header can carry the plan, and a host can send a plan over LAN.

/// How a squad approaches. The sim turns it into spawn geometry and arrival timing; the bots' own AI does the rest.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Default)]
#[repr(u8)]
pub enum Tactic {
    /// One tight cluster from one bearing, all at once.
    #[default]
    Swarm = 0,
    /// Two halves of the squad on opposite flanks of the player.
    Pincer = 1,
    /// A ring around the player, held back so every bot arrives at the same moment.
    SyncStrike = 2,
}

pub const TACTICS: [Tactic; 3] = [Tactic::Swarm, Tactic::Pincer, Tactic::SyncStrike];

impl Tactic {
    pub fn from_index(i: u8) -> Tactic {
        match i {
            1 => Tactic::Pincer,
            2 => Tactic::SyncStrike,
            _ => Tactic::Swarm,
        }
    }
    pub fn name(self) -> &'static str {
        match self {
            Tactic::Swarm => "SWARM",
            Tactic::Pincer => "PINCER",
            Tactic::SyncStrike => "SYNCHRONIZED STRIKE",
        }
    }
    /// The pressure at which the director starts to use it (swarm is always available): complexity rises with how little the player is scratched.
    pub fn unlock_pressure(self) -> f32 {
        match self {
            Tactic::Swarm => 0.0,
            Tactic::Pincer => 0.6,
            Tactic::SyncStrike => 1.6,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum SquadTactic {
    #[default]
    Aggressive,
    Cautious,
    Defensive,
}

#[derive(Clone, Debug, PartialEq)]
pub struct SquadPlan {
    /// Index into the sim's enemy templates.
    pub template: u16,
    pub count: u8,
    pub tactic: Tactic,
    /// Combat stance for the squad (P2.6): Aggressive (0.6x range, never retreats), Cautious (1.2x range, cover below 40%), Defensive (holds anchor, chases 50 m).
    pub stance: Option<SquadTactic>,
    /// Radians from the direction the player's torso faces when the wave starts (0 ahead, pi behind, pi/2 to the side).
    pub bearing: f32,
    /// Metres of scatter inside the squad's cluster.
    pub spread: f32,
    /// The template of each bot of the squad when they differ (graded variants of one design: the app lists them here); empty means every bot is `template`.
    pub per_bot: Vec<u16>,
    /// A factor on its bots' preferred range (1: their own); the evolved genome's.
    pub range: f32,
    /// The gene pool genome it carries (`genes.rs`), when the director evolves.
    pub genome: Option<u8>,
}

impl Default for SquadPlan {
    fn default() -> Self {
        Self { template: 0, count: 1, tactic: Tactic::Swarm, stance: None, bearing: 0.0, spread: 10.0, per_bot: Vec::new(), range: 1.0, genome: None }
    }
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WavePlan {
    pub wave: u32,
    pub squads: Vec<SquadPlan>,
    /// The bosses' tuning from what earlier bosses learned (`bosses.rs`): a weight per move (ring, charge, summon) and a pace factor on the
    /// idle between moves. None: the fixed move order.
    pub boss: Option<[f32; 4]>,
}

impl WavePlan {
    pub fn total(&self) -> usize {
        self.squads.iter().map(|s| s.count as usize).sum()
    }
}
