//! What a wave measured, as plain integers and floats counted at damage events (never per bot per frame). The sim fills it, the director learns from it.

/// The player model's style keys are G's ten elements, in G's numbering: 0 raw, 1 fire, 2 ice, 3 lightning, 4 vortex, 5 poison, 6 explosion,
/// 7 kinetic, 8 pierce, 9 vampiric. Packet shots carry their dominant element; the four classic weapons map to kinetic (7), vortex (4) and
/// explosion (6, for the explosive shell and the nuclear warhead).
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
    /// The style key (element) of the last hit the player landed on it, to credit the kill.
    pub last_hit: u8,
}

#[derive(Clone, Debug, Default, PartialEq)]
pub struct WaveTelemetry {
    pub wave: u32,
    /// Damage the player dealt, by weapon kind; and kills by the weapon that landed the last hit.
    pub dmg_by_weapon: [f32; STYLE_KEYS],
    pub kills_by_weapon: [u32; STYLE_KEYS],
    /// Damage the player took, and the player's hit points when the wave began.
    pub taken: f32,
    /// Damage the player took from the table itself (hazards, vents, shells on the ground, swarm bites): kept apart, so no enemy tactic gets credit for it.
    pub taken_env: f32,
    pub player_ehp: f32,
    /// The most of its body the player had lost at any moment of the wave (0..1): the director's measure of how hard the wave pushed.
    pub worst: f32,
    pub ticks: u32,
    /// The player was destroyed in this wave (the wave did not end in a clear).
    pub died: bool,
    pub enemies: Vec<EnemyRecord>,
    /// How the player fought (range, strafing, retreats, the opening): what the AI learns the player from (`profile.rs`).
    pub habits: crate::profile::WaveHabits,
    /// Each boss move's damage to the player and its uses this wave (ring, charge, summon; a summon's scouts count for it).
    pub boss_moves: [(f32, u32); 3],
}

impl WaveTelemetry {
    pub fn enemy_ehp(&self) -> f32 {
        self.enemies.iter().map(|e| e.hp).sum()
    }
}
