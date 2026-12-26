//! A boss's moves (P3.2): three telegraphed attacks it cycles through, each readable before it lands. The state machine is pure (ticks in, events out); the world
//! does what an event says. Idle, then a one-second tell (the HUD names the move and the boss glows), then the move: a **ring** of shots all the way round, a
//! **charge** down a lane that locks before it goes, or a **summon** of two scouts (from wave 50, as the user's design has support bots from there).

pub const IDLE_TICKS: u32 = 240;
pub const TELL_TICKS: u32 = 60;
pub const CHARGE_TICKS: u32 = 60;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Move {
    Ring = 0,
    Charge = 1,
    Summon = 2,
}

impl Move {
    pub fn name(self) -> &'static str {
        match self {
            Move::Ring => "RING OF FIRE",
            Move::Charge => "CHARGE",
            Move::Summon => "SUMMONS REINFORCEMENTS",
        }
    }
    pub fn from_index(i: u8) -> Option<Move> {
        match i {
            0 => Some(Move::Ring),
            1 => Some(Move::Charge),
            2 => Some(Move::Summon),
            _ => None,
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Phase {
    Idle(u32),
    Tell(Move, u32),
    Charging(u32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BossState {
    pub phase: Phase,
    /// Moves made so far in this fight.
    pub round: u32,
}

/// What a step asks the world to do.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Event {
    /// A tell just began: name the move.
    Telegraph(Move),
    /// The tell is over: do it now (a charge then lasts `CHARGE_TICKS` of `Phase::Charging`).
    Fire(Move),
}

/// The move of round `round` at `wave`: ring, charge, ring, then a summon from wave 50 (another charge before it).
pub fn move_for(round: u32, wave: u32) -> Move {
    match round % 4 {
        0 | 2 => Move::Ring,
        1 => Move::Charge,
        _ if wave >= 50 => Move::Summon,
        _ => Move::Charge,
    }
}

impl BossState {
    pub fn new() -> BossState {
        BossState { phase: Phase::Idle(IDLE_TICKS), round: 0 }
    }

    /// Whether the boss is charging this tick.
    pub fn charging(&self) -> bool {
        matches!(self.phase, Phase::Charging(_))
    }

    /// The tell in progress, as (move, share done 0 to 1).
    pub fn tell(&self) -> Option<(Move, f32)> {
        match self.phase {
            Phase::Tell(m, left) => Some((m, 1.0 - left as f32 / TELL_TICKS as f32)),
            _ => None,
        }
    }

    /// One tick at `wave`.
    pub fn step(&mut self, wave: u32) -> Option<Event> {
        self.step_tuned(wave, 0.0, None)
    }

    /// One tick, tuned by what earlier bosses learned (`tune`: a weight per move and a pace factor on the idle; `r` in 0..1 picks the move).
    /// The tell is never shortened. A summon is only picked from wave 50, as in the fixed order.
    pub fn step_tuned(&mut self, wave: u32, r: f32, tune: Option<[f32; 4]>) -> Option<Event> {
        let idle = tune.map_or(IDLE_TICKS, |t| (IDLE_TICKS as f32 * t[3].clamp(0.5, 1.0)) as u32);
        match self.phase {
            Phase::Idle(0) => {
                let m = match tune {
                    Some(t) => {
                        let w = [t[0].max(0.0), t[1].max(0.0), if wave >= 50 { t[2].max(0.0) } else { 0.0 }];
                        let total: f32 = w.iter().sum();
                        let mut x = r * total;
                        let mut pick = Move::Ring;
                        for (k, v) in w.iter().enumerate() {
                            if x < *v {
                                pick = Move::from_index(k as u8).unwrap_or(Move::Ring);
                                break;
                            }
                            x -= v;
                        }
                        if total <= 0.0 {
                            move_for(self.round, wave)
                        } else {
                            pick
                        }
                    }
                    None => move_for(self.round, wave),
                };
                self.phase = Phase::Tell(m, TELL_TICKS);
                Some(Event::Telegraph(m))
            }
            Phase::Idle(n) => {
                self.phase = Phase::Idle(n - 1);
                None
            }
            Phase::Tell(m, 0) => {
                self.round += 1;
                self.phase = if m == Move::Charge { Phase::Charging(CHARGE_TICKS) } else { Phase::Idle(idle) };
                Some(Event::Fire(m))
            }
            Phase::Tell(m, n) => {
                self.phase = Phase::Tell(m, n - 1);
                None
            }
            Phase::Charging(0) => {
                self.phase = Phase::Idle(idle);
                None
            }
            Phase::Charging(n) => {
                self.phase = Phase::Charging(n - 1);
                None
            }
        }
    }
}

impl Default for BossState {
    fn default() -> Self {
        BossState::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_move_is_told_a_second_before_it_lands_and_they_cycle() {
        let mut b = BossState::new();
        let mut log: Vec<(u32, Event)> = Vec::new();
        for t in 0..2400u32 {
            if let Some(e) = b.step(40) {
                log.push((t, e));
            }
        }
        // the first tell comes after the idle, and the fire exactly one tell later
        assert_eq!(log[0], (IDLE_TICKS, Event::Telegraph(Move::Ring)));
        assert_eq!(log[1], (IDLE_TICKS + TELL_TICKS + 1, Event::Fire(Move::Ring)));
        let moves: Vec<Move> = log.iter().filter_map(|(_, e)| if let Event::Fire(m) = e { Some(*m) } else { None }).collect();
        assert_eq!(&moves[..4], &[Move::Ring, Move::Charge, Move::Ring, Move::Charge], "no summon before wave 50");
        // every fire has a telegraph of the same move before it
        for w in log.windows(2) {
            if let (Event::Telegraph(a), Event::Fire(c)) = (w[0].1, w[1].1) {
                assert_eq!(a, c);
            }
        }
    }

    #[test]
    fn from_wave_fifty_the_fourth_move_is_a_summon_and_a_charge_lasts_a_second() {
        assert_eq!(move_for(3, 50), Move::Summon);
        assert_eq!(move_for(3, 49), Move::Charge);
        let mut b = BossState { phase: Phase::Tell(Move::Charge, 0), round: 1 };
        assert_eq!(b.step(60), Some(Event::Fire(Move::Charge)));
        let mut ticks = 0;
        while b.charging() {
            b.step(60);
            ticks += 1;
            assert!(ticks < 500);
        }
        assert_eq!(ticks, CHARGE_TICKS + 1);
        assert_eq!(Move::from_index(Move::Summon as u8), Some(Move::Summon));
    }
}
