//! The wave director and the War Room's learning (see `docs/LEARNING_WARROOM.md`). Pure data and arithmetic: no GL, no clock, nothing from the sim
//! except plain numbers handed in. The sim depends on this crate (for `WavePlan` and `WaveTelemetry`), never the other way round.

pub mod bosses;
pub mod director;
pub mod doctrine;
pub mod genes;
pub mod model;
pub mod plan;
pub mod pool;
pub mod profile;
pub mod telemetry;

pub use director::{exploit_for, style_name, Director, TemplateInfo, WaveContext, WaveReview};
pub use doctrine::Doctrine;
pub use genes::{GenePool, Genome};
pub use model::PlayerModel;
pub use plan::{SquadPlan, Tactic, WavePlan, TACTICS};
pub use pool::{Entry, Evidence, Pool};
pub use profile::{Lesson, PlayerProfile, Tweak, WaveHabits};
pub use telemetry::{EnemyRecord, WaveTelemetry, STYLE_KEYS};
