//! The arch-enemy (from the road map, 2026-11-28: make the AI's learning visible with a named arch-enemy). An enemy bot
//! that costs the player a life gets a name and comes back `RETURN_AFTER` waves later, bigger, harder-hitting and shielded, announced. If it
//! gets the player again it gains a title and comes back stronger still; destroyed, it is gone and leaves a fine Splitter behind.
//! The name is a pure function of the run seed and the wave it struck, so it replays.
use pixbots_sim::EnemyTemplate;

pub const RETURN_AFTER: u32 = 3;
const FIRST: [&str; 12] = ["Rust", "Grim", "Scrap", "Iron", "Static", "Burnt", "Hollow", "Rivet", "Cinder", "Gutter", "Sprocket", "Tin"];
const LAST: [&str; 12] = ["jaw", "fang", "gauge", "spark", "saw", "bolt", "grind", "maw", "crank", "shard", "hook", "clamp"];
const TITLES: [&str; 5] = ["", " the Persistent", " the Unkind", " the Inevitable", " the Last Thing You See"];

#[derive(Clone, Debug, PartialEq)]
pub struct ArchEnemy {
    pub name: String,
    /// The roster design it is built on (a base template index).
    pub template: u16,
    /// How many times it has taken a life (1 the first).
    pub level: u8,
    /// The wave it first struck, and the wave it comes back on.
    pub took_wave: u32,
    pub due: u32,
    /// Its template index while it is on the table.
    pub on_table: Option<u16>,
}

impl ArchEnemy {
    pub fn new(seed: u32, wave: u32, template: u16) -> ArchEnemy {
        let h = seed.wrapping_mul(2654435761) ^ wave.wrapping_mul(40503) ^ (template as u32).wrapping_mul(97);
        let name = format!("{}{}", FIRST[(h % 12) as usize], LAST[((h / 12) % 12) as usize]);
        ArchEnemy { name, template, level: 1, took_wave: wave, due: wave + RETURN_AFTER, on_table: None }
    }

    /// Its name with the title it has earned.
    pub fn full_name(&self) -> String {
        format!("{}{}", self.name, TITLES[(self.level as usize - 1).min(TITLES.len() - 1)]).to_uppercase()
    }

    /// It got the player again: a step up, and back in a few waves.
    pub fn struck_again(&mut self, wave: u32) {
        self.level = self.level.saturating_add(1);
        self.due = wave + RETURN_AFTER;
        self.on_table = None;
    }
}

/// Make a template the arch-enemy: bigger, its guns harder, a shield, a steadier aim, more of each with every life it has taken.
pub fn boost(t: &mut EnemyTemplate, level: u8) {
    let l = level.max(1) as f32;
    t.scale *= 1.1 + 0.08 * l;
    for m in &mut t.mounts {
        m.damage *= 1.0 + 0.25 * l;
    }
    t.shield = (t.shield + 0.2 + 0.1 * l).min(0.8);
    t.ai.aim_noise *= 0.75;
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_arch_enemy_has_a_steady_name_and_grows_with_each_life_it_takes() {
        let n = ArchEnemy::new(7, 12, 2);
        assert_eq!(n, ArchEnemy::new(7, 12, 2), "the same run gives the same name");
        assert_eq!(n.due, 12 + RETURN_AFTER);
        let mut m = n.clone();
        m.struck_again(16);
        assert_eq!((m.level, m.due), (2, 16 + RETURN_AFTER));
        assert!(m.full_name().ends_with("THE PERSISTENT"), "{}", m.full_name());
        let base = crate::enemies::Roster::load_with(7, 0, true, 1, true).templates[0].clone();
        let (mut a, mut b) = (base.clone(), base.clone());
        boost(&mut a, 1);
        boost(&mut b, 3);
        assert!(b.scale > a.scale && a.scale > base.scale && b.shield >= a.shield);
    }
}
