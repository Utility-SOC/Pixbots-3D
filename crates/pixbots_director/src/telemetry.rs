//! What a wave measured, as plain integers and floats counted at damage events (never per bot per frame). The sim fills it, the director learns from it.

/// Weapon kinds as the sim numbers them: 0 kinetic, 1 vortex, 2 explosive, 3 nuclear. The player model keys its style by these four for now;
/// slots 4-9 are reserved for G's elements once packets drive the weapons.
pub const STYLE_KEYS: usize = 10;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct EnemyRecord {
    pub template: u16,
    pub squad: u8,
    pub tactic: u8,
    /// Damage this bot did to the player.
    pub dealt: f32,
    pub alive_ticks: u32,
    pub killed: bool,
    /// Its hit points at spawn, for the wave's total.
    pub hp: f32,
    /// The weapon kind (0-3) of the last hit the player landed on it, to credit the kill.
    pub last_hit: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaveTelemetry {
    pub wave: u32,
    /// Damage the player dealt, by weapon kind; and kills by the weapon that landed the last hit.
    pub dmg_by_weapon: [f32; 4],
    pub kills_by_weapon: [u32; 4],
    /// Damage the player took, and the player's hit points when the wave began.
    pub taken: f32,
    pub player_ehp: f32,
    pub ticks: u32,
    /// The player was destroyed in this wave (the wave did not end in a clear).
    pub died: bool,
    pub enemies: Vec<EnemyRecord>,
}

impl WaveTelemetry {
    pub fn enemy_ehp(&self) -> f32 {
        self.enemies.iter().map(|e| e.hp).sum()
    }
}
