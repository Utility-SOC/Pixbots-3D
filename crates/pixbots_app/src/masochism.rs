//! Masochism (P4.5, `docs/archive/TODO.md`: Hades-pact style, opt-in): levels that make the enemy side harder one step at a time, cosmetic prestige only. Level n turns on the
//! first n of the steps below, all together. **Clear level n to unlock n + 1, per maker** (the chassis you started with): clearing is reaching the end of act one
//! (wave 25, the first tournament's door) with the level on. Progress is `<data>/masochism.txt` (`maker level` lines).

use std::path::Path;

pub const MAX_LEVEL: u8 = 6;

/// What a level asks of the game.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Level {
    /// Enemies per wave, as a multiple of the curve.
    pub enemy_count: f32,
    pub enemy_speed: f32,
    pub enemy_damage: f32,
    /// ON A BUDGET: the bot's tiles cost points and the garage keeps it within the wave's budget (the point buy).
    pub budget: bool,
}

/// The five steps: more enemies, then quicker, then harder-hitting, then more again, then everything harder still.
/// Then ON A BUDGET (the user, 2026-11-28): the point buy, `pixbots_build::budget`.
pub const STEPS: [(&str, f32, f32, f32); 6] = [
    ("SWARM", 1.25, 1.0, 1.0),
    ("QUICK", 1.0, 1.15, 1.0),
    ("BRUTAL", 1.0, 1.0, 1.3),
    ("CROWDED", 1.2, 1.0, 1.0),
    ("NO MERCY", 1.0, 1.1, 1.4),
    ("ON A BUDGET", 1.0, 1.0, 1.0),
];

pub fn names(level: u8) -> Vec<&'static str> {
    STEPS.iter().take(level.min(MAX_LEVEL) as usize).map(|s| s.0).collect()
}

/// What level `n` does (level 0 is the plain game).
pub fn level(n: u8) -> Level {
    let mut l = Level { enemy_count: 1.0, enemy_speed: 1.0, enemy_damage: 1.0, budget: n >= 6 };
    for s in STEPS.iter().take(n.min(MAX_LEVEL) as usize) {
        l.enemy_count *= s.1;
        l.enemy_speed *= s.2;
        l.enemy_damage *= s.3;
    }
    l
}

/// The highest level `maker` may play: one past the highest cleared (and 1 to start).
pub fn unlocked(dir: &Path, maker: usize) -> u8 {
    let cleared = cleared(dir, maker);
    (cleared + 1).min(MAX_LEVEL)
}

/// The highest level cleared with `maker`.
pub fn cleared(dir: &Path, maker: usize) -> u8 {
    let Ok(t) = std::fs::read_to_string(dir.join("masochism.txt")) else { return 0 };
    t.lines()
        .filter_map(|l| {
            let mut w = l.split_whitespace();
            let (m, lv) = (w.next()?.parse::<usize>().ok()?, w.next()?.parse::<u8>().ok()?);
            (m == maker).then_some(lv)
        })
        .max()
        .unwrap_or(0)
}

/// Record that level `lv` was cleared with `maker`; returns whether it opened a new level.
pub fn record_clear(dir: &Path, maker: usize, lv: u8) -> bool {
    if lv == 0 || lv > MAX_LEVEL || cleared(dir, maker) >= lv {
        return false;
    }
    let old = std::fs::read_to_string(dir.join("masochism.txt")).unwrap_or_default();
    let mut lines: Vec<String> =
        old.lines().filter(|l| l.split_whitespace().next().and_then(|m| m.parse::<usize>().ok()) != Some(maker)).map(String::from).collect();
    lines.push(format!("{maker} {lv}"));
    let _ = std::fs::create_dir_all(dir);
    std::fs::write(dir.join("masochism.txt"), lines.join("\n") + "\n").is_ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn levels_stack_and_level_zero_is_the_plain_game() {
        assert_eq!(level(0), Level { enemy_count: 1.0, enemy_speed: 1.0, enemy_damage: 1.0, budget: false });
        assert!(level(6).budget && !level(5).budget);
        assert!(level(1).enemy_count > 1.0 && level(1).enemy_speed == 1.0);
        assert!(level(3).enemy_speed > 1.0 && level(3).enemy_damage > 1.0 && level(3).enemy_count >= level(1).enemy_count);
        assert!(level(5).enemy_damage > level(3).enemy_damage);
        assert_eq!(names(2), vec!["SWARM", "QUICK"]);
        assert_eq!(level(99), level(6));
    }

    #[test]
    fn clear_a_level_to_unlock_the_next_per_maker() {
        let d = std::env::temp_dir().join(format!("pixbots_maso_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        assert_eq!((unlocked(&d, 2), unlocked(&d, 5)), (1, 1), "everyone starts at level 1");
        assert!(record_clear(&d, 2, 1));
        assert_eq!(unlocked(&d, 2), 2);
        assert_eq!(unlocked(&d, 5), 1, "another maker has not cleared anything");
        assert!(!record_clear(&d, 2, 1), "clearing it again opens nothing");
        assert!(record_clear(&d, 2, 2) && record_clear(&d, 2, 5));
        assert_eq!(unlocked(&d, 2), MAX_LEVEL, "the top is the top");
        assert!(!record_clear(&d, 2, 0) && !record_clear(&d, 2, 9));
        let _ = std::fs::remove_dir_all(&d);
    }
}
