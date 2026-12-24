//! CPU bot controller (`CpuBotBrain`) and solo-play roster builder (`solo_seats_for`).
//!
//! Uses `pixbots_sim::ai::command_for` so CPU teammates and CPU opponents obey the exact same
//! physics, hex-build stats, and weapon rules as human players, with optional objective-seeking
//! navigation for modes like Rooftop Hold, Micro-MOBA, and X-Hero Siege.

use pixbots_dmath::Det as _;
use crate::{starter_build, BotSeat, BotSkill, ModeId, ModeObjective, ModePlugin, SeatKind};
use pixbots_build::Build;
use pixbots_sim::ai::{command_for, nearest_enemy, AiParams};
use pixbots_sim::command::PlayerCommand;
use pixbots_sim::MechState;

/// Named AI characters used to clearly label CPU-filled seats (`Name [BOT]`).
pub const BOT_NAMES: [&str; 12] = [
    "Arthur [BOT]",
    "Beatrice [BOT]",
    "Maya [BOT]",
    "Grog [BOT]",
    "Silas [BOT]",
    "Vesper [BOT]",
    "Kestrel [BOT]",
    "Cinder [BOT]",
    "Torque [BOT]",
    "Atlas [BOT]",
    "Rook [BOT]",
    "Nova [BOT]",
];

/// Map a [`BotSkill`] tier to [`pixbots_sim::AiParams`] (CS/Quake-style reaction, aim cone, lead).
pub fn ai_params_for(skill: BotSkill) -> AiParams {
    match skill {
        BotSkill::Novice => AiParams {
            preferred_range: 135.0,
            strafe: 0.25,
            aim_noise: 0.12,
            burst_on: 25,
            burst_off: 70,
            lead: 0.0,
            chase_below: 0.0,
            mirror: 0.0,
            focus: 0.0,
            irregular: false,
            wariness: 0.0,
        },
        BotSkill::Normal => AiParams {
            preferred_range: 120.0,
            strafe: 0.45,
            aim_noise: 0.05,
            burst_on: 40,
            burst_off: 50,
            lead: 0.25,
            chase_below: 0.0,
            mirror: 0.15,
            focus: 0.0,
            irregular: true,
            wariness: 0.4,
        },
        BotSkill::Hard => AiParams {
            preferred_range: 110.0,
            strafe: 0.65,
            aim_noise: 0.025,
            burst_on: 55,
            burst_off: 35,
            lead: 0.60,
            chase_below: 0.20,
            mirror: 0.40,
            focus: 60.0,
            irregular: true,
            wariness: 0.7,
        },
        BotSkill::Ace => AiParams {
            preferred_range: 100.0,
            strafe: 0.80,
            aim_noise: 0.01,
            burst_on: 70,
            burst_off: 25,
            lead: 0.90,
            chase_below: 0.35,
            mirror: 0.70,
            focus: 80.0,
            irregular: true,
            wariness: 0.9,
        },
    }
}

/// Deterministic per-seat CPU controller producing [`PlayerCommand`]s every tick.
#[derive(Clone, Debug)]
pub struct CpuBotBrain {
    pub slot: usize,
    pub skill: BotSkill,
    seq: u32,
    noise: (f32, f32),
    rng_state: u64,
}

impl CpuBotBrain {
    pub fn new(slot: usize, skill: BotSkill, seed: u64) -> Self {
        Self {
            slot,
            skill,
            seq: 0,
            noise: (0.0, 0.0),
            rng_state: seed ^ ((slot as u64 + 1).wrapping_mul(0x9E37_79B9_7F4A_7C15)),
        }
    }

    fn next_f32(&mut self) -> f32 {
        self.rng_state = self.rng_state.wrapping_add(0x9E37_79B9_7F4A_7C15);
        let mut z = self.rng_state;
        z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
        let u = ((z ^ (z >> 31)) >> 40) as u32;
        u as f32 * (1.0 / 16_777_216.0)
    }

    /// Compute one tick's [`PlayerCommand`] for `self.slot`.
    pub fn next_command(
        &mut self,
        mechs: &[MechState],
        objectives: &[ModeObjective],
        tick: u32,
    ) -> PlayerCommand {
        self.seq = self.seq.wrapping_add(1);
        let Some(me) = mechs.get(self.slot) else {
            return PlayerCommand {
                player: self.slot as u8,
                seq: self.seq,
                ..Default::default()
            };
        };
        if me.dead {
            return PlayerCommand {
                player: self.slot as u8,
                seq: self.seq,
                ..Default::default()
            };
        }

        let params = ai_params_for(self.skill);
        let refresh = match self.skill {
            BotSkill::Novice => 36,
            BotSkill::Normal => 28,
            BotSkill::Hard => 20,
            BotSkill::Ace => 14,
        };
        if tick % refresh == 0 {
            self.noise = (
                (self.next_f32() * 2.0 - 1.0) * params.aim_noise,
                (self.next_f32() * 2.0 - 1.0) * params.aim_noise * 0.5,
            );
        }

        // If an objective is active (neutral or belonging to the enemy team) and we are not already
        // engaged right on top of it, steer toward it while fighting.
        let nav = pick_objective_dir(me, objectives, nearest_enemy(mechs, self.slot), mechs);
        let mut cmd = command_for(mechs, self.slot, &params, tick, self.noise, self.seq, nav);
        cmd.player = self.slot as u8;
        cmd
    }
}

fn pick_objective_dir(
    me: &MechState,
    objectives: &[ModeObjective],
    foe: Option<usize>,
    mechs: &[MechState],
) -> Option<[f32; 2]> {
    let away = |o: &&ModeObjective| (o.pos[0] - me.pos[0]).dhypot(o.pos[2] - me.pos[2]);
    let nearest = |ours: bool| objectives.iter().filter(|o| o.team.is_none_or(|t| t != me.team) != ours).min_by(|a, b| away(a).total_cmp(&away(b)));
    let Some(target_obj) = nearest(false) else {
        // nothing to take, something to hold: never stray far from it, whatever it is chasing
        let own = nearest(true)?;
        let (dx, dz) = (own.pos[0] - me.pos[0], own.pos[2] - me.pos[2]);
        let dist = dx.dhypot(dz);
        return (dist > own.radius * 2.0).then(|| [dx / dist, dz / dist]);
    };
    let dx = target_obj.pos[0] - me.pos[0];
    let dz = target_obj.pos[2] - me.pos[2];
    let dist = dx.dhypot(dz);
    // Stay inside capture radius if already there and fighting an enemy; otherwise head toward it.
    let close_foe = foe
        .and_then(|i| mechs.get(i))
        .is_some_and(|e| (e.pos[0] - me.pos[0]).dhypot(e.pos[2] - me.pos[2]) < 75.0);
    if dist > target_obj.radius.max(12.0) * 0.75 && (!close_foe || dist > 110.0) && dist > 1e-3 {
        Some([dx / dist, dz / dist])
    } else {
        None
    }
}

/// Build a solo-play seat roster (Seat 0 = Human, remaining seats = labelled CPU bots) for `mode`.
pub fn solo_seats_for(mode: &dyn ModePlugin, human_build: Option<Build>, skill: BotSkill) -> Vec<BotSeat> {
    seats_for(mode, vec![("Player".to_string(), human_build.unwrap_or_else(starter_build))], skill)
}

/// The seats of a match: the people first, in order (seat i is person i), then CPU bots up to the mode's usual table.
pub fn seats_for(mode: &dyn ModePlugin, humans: Vec<(String, Build)>, skill: BotSkill) -> Vec<BotSeat> {
    let meta = mode.meta();
    let base = humans.first().map_or_else(starter_build, |h| h.1.clone());
    let total = match meta.id {
        ModeId::CoopWaves | ModeId::XHeroSiege => 3usize,
        ModeId::PvpLaneDefense => 2usize,
        ModeId::MicroMoba => 4usize,
        ModeId::ArenaBrawl => 6usize,
        ModeId::RooftopHold => 4usize,
        ModeId::ArchEnemyHunt => 4usize,
        ModeId::ChampionshipNight => 4usize,
        ModeId::GarageGhosts => 2usize,
        ModeId::DailyTable => 1usize,
        ModeId::SalvageWar => 4usize,
        ModeId::Custom => meta.max_players as usize,
    }
    .clamp(meta.min_players as usize, meta.max_players as usize)
    .max(humans.len());

    let mut seats = Vec::with_capacity(total);
    for i in 0..total {
        let team = match meta.id {
            ModeId::CoopWaves | ModeId::XHeroSiege | ModeId::DailyTable => 0,
            ModeId::ArchEnemyHunt => if i == 0 { 0 } else if i == total - 1 { 1 } else { 0 },
            ModeId::PvpLaneDefense | ModeId::MicroMoba | ModeId::RooftopHold | ModeId::SalvageWar => (i % 2) as u8,
            ModeId::ArenaBrawl | ModeId::ChampionshipNight | ModeId::GarageGhosts => i as u8,
            // a player's mode: two sides take turns, otherwise everyone is together
            ModeId::Custom => if meta.supports_pvp { (i % 2) as u8 } else { 0 },
        };
        let (kind, build) = match humans.get(i) {
            Some((name, build)) => (SeatKind::Human { name: name.clone() }, build.clone()),
            None => (SeatKind::CpuBot { name: BOT_NAMES[(i - humans.len()) % BOT_NAMES.len()].to_string(), skill }, base.clone()),
        };
        seats.push(BotSeat {
            slot: i,
            team,
            kind,
            build,
        });
    }
    seats
}
