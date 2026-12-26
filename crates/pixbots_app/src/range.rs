//! The Test Range: fire the build at a dummy and count what it really does.
//!
//! A scratch world holds the bot and one stationary dummy 80 m ahead: a tall block of cubes with far more hit points than any build can chew through
//! in the test, so the number is damage dealt, not damage until it died. The bot holds the fire button for the whole run, as a player would, and the
//! report is what the dummy lost. It uses the real simulation (packets, patterns, statuses, the charge meter), so it is the honest figure the delta
//! tooltips only estimate from the energy. Deterministic: the same build always reports the same numbers.

use pixbots_build::{Build, Chassis};
use pixbots_sim::body::{BodySpec, CubeSpec, GROUP_TORSO};
use pixbots_sim::command::{PlayerCommand, BTN_FIRE_1};
use pixbots_sim::{Mobility, World, TICK_HZ};

/// What one run measured.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Report {
    pub seconds: f32,
    /// Hit points the dummy lost over the run.
    pub total: f32,
    /// `total` per second.
    pub dps: f32,
    /// The best single second.
    pub best_second: f32,
}

impl Report {
    pub fn say(&self) -> String {
        format!(
            "test range, {:.0} s: {} damage per second ({} in all, best second {})",
            self.seconds,
            group(self.dps),
            group(self.total),
            group(self.best_second)
        )
    }
}

/// 12345.6 -> "12,346".
fn group(v: f32) -> String {
    let n = v.round().max(0.0) as u64;
    let s = n.to_string();
    let mut out = String::new();
    for (i, c) in s.chars().enumerate() {
        if i > 0 && (s.len() - i).is_multiple_of(3) {
            out.push(',');
        }
        out.push(c);
    }
    out
}

/// A 5 x 7 x 5 block of cubes, each with a million hit points, the core in the middle. Seven cubes tall so shots fired level from the chest still hit it.
fn dummy() -> BodySpec {
    let mut cubes = Vec::new();
    for x in -2..=2 {
        for y in 0..7 {
            for z in -2..=2 {
                cubes.push(CubeSpec { cell: [x, y, z], group: GROUP_TORSO, hp: 1.0e6, core: x == 0 && y == 3 && z == 0, head: false });
            }
        }
    }
    BodySpec { cubes, rig: None, arms: None }
}

/// Run `build` against the dummy for `seconds` and report what it did.
pub fn run(build: &Build, chassis: &Chassis, packets: bool, seconds: f32) -> Report {
    let mut w = World::new(7, 1);
    w.set_weapon(0, pixbots_sim::WeaponSpec::DEMO);
    w.set_body(0, &pixbots_build::body_spec(build, chassis));
    let mz = pixbots_build::muzzles(build, chassis);
    if !mz.is_empty() {
        w.set_muzzles(0, mz);
    }
    if packets {
        w.set_mounts(0, pixbots_build::shots::mount_specs(build, chassis, &pixbots_build::simulate_build(build)));
    }
    w.add_bot(1, [0.0, 0.0, -80.0], 0.0, &dummy(), Vec::new(), Mobility::default(), None, 0);
    let lost = |w: &World| w.body(1).map_or(0.0, |b| b.max_hp() * (1.0 - b.integrity()));
    let (mut seq, mut last, mut best) = (0u32, 0.0f32, 0.0f32);
    for t in 0..(seconds * TICK_HZ as f32) as u32 {
        seq += 1;
        w.tick(&[PlayerCommand { player: 0, seq, buttons: BTN_FIRE_1, ..Default::default() }]);
        if (t + 1) % TICK_HZ == 0 {
            let now = lost(&w);
            best = best.max(now - last);
            last = now;
        }
    }
    let total = lost(&w);
    Report { seconds, total, dps: total / seconds, best_second: best }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn starter() -> Build {
        pixbots_build::load_build(concat!(env!("CARGO_MANIFEST_DIR"), "/../../config/builds/starter.json")).unwrap()
    }

    #[test]
    fn numbers_read_with_thousands_separators() {
        assert_eq!([0.0, 999.4, 1234.6, 1_000_000.0].map(group), ["0", "999", "1,235", "1,000,000"]);
    }

    #[test]
    fn the_starter_does_damage_and_the_same_build_always_reports_the_same_numbers() {
        let (b, chassis) = (starter(), Chassis::standard());
        let a = run(&b, &chassis, true, 4.0);
        assert!(a.dps > 0.0, "{a:?}");
        assert_eq!(a, run(&b, &chassis, true, 4.0), "same build, same numbers");
    }
}
