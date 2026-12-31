//! Player input as one small, quantised, serialisable command per tick.

pub const BTN_FIRE_1: u32 = 1 << 0;
/// Alpha strike: fires every weapon mount at once, whatever its group, while held.
pub const BTN_FIRE_2: u32 = 1 << 1;
pub const BTN_FIRE_3: u32 = 1 << 2;
pub const BTN_JUMPJET: u32 = 1 << 3;
pub const BTN_BRAKE: u32 = 1 << 4;
/// Torso locked to the legs: the aim point follows the leg heading instead of the mouse.
pub const BTN_TORSO_LOCK: u32 = 1 << 5;
/// Engine-power throttle (MechWarrior style): `throttle` moves a persistent lever, the bot holds that speed with no key held.
pub const BTN_CRUISE: u32 = 1 << 6;
/// Cursor aim: `torso_turn` is the yaw offset (mrad) of the aim from the torso heading and `torso_pitch` the absolute aim pitch (mrad),
/// both set by the client from where the mouse cursor points; the torso chases that aim with weight (offset = how hard it turns).
pub const BTN_CURSOR: u32 = 1 << 7;
/// Confirm: start the next wave from the garage, or restart after game over (acts on the press, not while held).
pub const BTN_CONFIRM: u32 = 1 << 8;
/// Heal pulse: a Heal Beacon fires its pulse on the press (when charged).
pub const BTN_HEAL: u32 = 1 << 9;
/// Cloak: toggles the Cloak Generator on the press.
pub const BTN_CLOAK: u32 = 1 << 10;
/// Drone orders: each press moves the flock on to its next order (follow, guard here, attack).
pub const BTN_ORDERS: u32 = 1 << 11;
/// Fire groups, MechWarrior style: `BTN_FIRE_1` is the trigger for the active group; these three act on the press. The next and previous group, and the
/// firing mode (single, chain, all).
pub const BTN_GROUP_NEXT: u32 = 1 << 13;
pub const BTN_GROUP_PREV: u32 = 1 << 14;
pub const BTN_FIRE_MODE: u32 = 1 << 15;
/// Power-ups (`powerup.rs`): use the selected one, and select the next (both act on the press).
pub const BTN_POWER: u32 = 1 << 16;
pub const BTN_POWER_NEXT: u32 = 1 << 17;
/// Drop a smoke grenade (needs a Smoke Grenade tile and a full charge).
pub const BTN_SMOKE: u32 = 1 << 18;
/// Game modes: picking a class, then buying its upgrades (1 to 3; 4 also picks the fourth class), and a mode's own purchases (5 and 6).
pub const BTN_SHOP_1: u32 = 1 << 19;
pub const BTN_SHOP_2: u32 = 1 << 20;
pub const BTN_SHOP_3: u32 = 1 << 21;
pub const BTN_SHOP_4: u32 = 1 << 22;
pub const BTN_SHOP_5: u32 = 1 << 23;
pub const BTN_SHOP_6: u32 = 1 << 24;
/// Lock the enemy nearest the crosshair, then the next (`world/targeting.rs`).
pub const BTN_TARGET: u32 = 1 << 25;
/// Lock the enemy closest to the bot, then the next one out; and go back to the one locked before (none: the furthest).
pub const BTN_TARGET_NEAR: u32 = 1 << 26;
pub const BTN_TARGET_BACK: u32 = 1 << 27;

/// `throttle`, `strafe`, `leg_turn` are -127..=127 (full deflection). `torso_turn` is the aim yaw change this tick in
/// 1/1000 radian units (so a mouse delta is quantised before it ever reaches the sim).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct PlayerCommand {
    pub player: u8,
    /// Monotonic per-player sequence number (used later for prediction and reconciliation).
    pub seq: u32,
    pub throttle: i8,
    pub strafe: i8,
    pub leg_turn: i8,
    pub torso_turn: i16,
    /// Aim pitch change this tick in 1/1000 radian units (positive = up).
    pub torso_pitch: i16,
    pub buttons: u32,
    /// Weapon select: 0 = keep the current weapon, n = switch to weapon n (1-based: kinetic, vortex, explosive, nuclear).
    pub weapon: u8,
    /// Where the camera is, as an offset from the bot in centimetres. Aim rays start here (so the reticle, which is drawn on screen, is
    /// exactly where the shots converge). [0, 0, 0] = no camera: aim from the bot's chest.
    pub eye: [i16; 3],
}

impl PlayerCommand {
    pub const WIRE_BYTES: usize = 1 + 4 + 1 + 1 + 1 + 2 + 2 + 4 + 1 + 6;

    pub fn write(&self, out: &mut Vec<u8>) {
        out.push(self.player);
        out.extend_from_slice(&self.seq.to_le_bytes());
        out.push(self.throttle as u8);
        out.push(self.strafe as u8);
        out.push(self.leg_turn as u8);
        out.extend_from_slice(&self.torso_turn.to_le_bytes());
        out.extend_from_slice(&self.torso_pitch.to_le_bytes());
        out.extend_from_slice(&self.buttons.to_le_bytes());
        out.push(self.weapon);
        for e in self.eye {
            out.extend_from_slice(&e.to_le_bytes());
        }
    }

    pub fn read(b: &[u8]) -> Option<(PlayerCommand, &[u8])> {
        if b.len() < Self::WIRE_BYTES {
            return None;
        }
        let c = PlayerCommand {
            player: b[0],
            seq: u32::from_le_bytes([b[1], b[2], b[3], b[4]]),
            throttle: b[5] as i8,
            strafe: b[6] as i8,
            leg_turn: b[7] as i8,
            torso_turn: i16::from_le_bytes([b[8], b[9]]),
            torso_pitch: i16::from_le_bytes([b[10], b[11]]),
            buttons: u32::from_le_bytes([b[12], b[13], b[14], b[15]]),
            weapon: b[16],
            eye: [i16::from_le_bytes([b[17], b[18]]), i16::from_le_bytes([b[19], b[20]]), i16::from_le_bytes([b[21], b[22]])],
        };
        Some((c, &b[Self::WIRE_BYTES..]))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn wire_round_trip() {
        let c = PlayerCommand {
            player: 2,
            seq: 99,
            throttle: -100,
            strafe: 5,
            leg_turn: 127,
            torso_turn: -321,
            torso_pitch: 150,
            buttons: BTN_FIRE_1 | BTN_JUMPJET,
            weapon: 3,
            eye: [-120, 2500, 4000],
        };
        let mut v = Vec::new();
        c.write(&mut v);
        assert_eq!(v.len(), PlayerCommand::WIRE_BYTES);
        let (d, rest) = PlayerCommand::read(&v).unwrap();
        assert_eq!(c, d);
        assert!(rest.is_empty());
    }

    #[test]
    fn short_buffer_is_rejected() {
        assert!(PlayerCommand::read(&[1, 2, 3]).is_none());
    }
}
