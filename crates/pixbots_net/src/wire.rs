//! Frames on a TCP stream: a little-endian u32 length (of what follows), a kind byte, the payload.
//! Kinds: [`CONTROL`] (a JSON [`crate::msg::Control`]), [`CMD`] (a client's command: u32 tick, then the command's wire bytes) and [`TICK`]
//! (the server's tick: u32 tick, u8 count, then that many commands).

use pixbots_sim::command::PlayerCommand;
use std::io::{self, Read, Write};

pub const CONTROL: u8 = 1;
pub const CMD: u8 = 2;
pub const TICK: u8 = 3;
/// No honest frame is bigger (a build's JSON is the largest thing sent, tens of kilobytes).
pub const MAX_FRAME: usize = 4 << 20;

#[derive(Clone, Debug, PartialEq)]
pub enum Frame {
    Control(crate::msg::Control),
    /// A client's command, meant for `tick` (the server uses each player's newest).
    Cmd {
        tick: u32,
        cmd: PlayerCommand,
    },
    /// Everyone's commands for `tick`.
    Tick {
        tick: u32,
        cmds: Vec<PlayerCommand>,
    },
}

pub fn encode(f: &Frame) -> Vec<u8> {
    let (kind, body) = match f {
        Frame::Control(c) => (CONTROL, serde_json::to_vec(c).unwrap_or_default()),
        Frame::Cmd { tick, cmd } => {
            let mut b = tick.to_le_bytes().to_vec();
            cmd.write(&mut b);
            (CMD, b)
        }
        Frame::Tick { tick, cmds } => {
            let mut b = tick.to_le_bytes().to_vec();
            b.push(cmds.len().min(255) as u8);
            for c in cmds.iter().take(255) {
                c.write(&mut b);
            }
            (TICK, b)
        }
    };
    let mut out = Vec::with_capacity(body.len() + 5);
    out.extend_from_slice(&((body.len() + 1) as u32).to_le_bytes());
    out.push(kind);
    out.extend_from_slice(&body);
    out
}

pub fn decode(kind: u8, body: &[u8]) -> Option<Frame> {
    match kind {
        CONTROL => serde_json::from_slice(body).ok().map(Frame::Control),
        CMD => {
            let tick = u32::from_le_bytes(body.get(..4)?.try_into().ok()?);
            let (cmd, _) = PlayerCommand::read(&body[4..])?;
            Some(Frame::Cmd { tick, cmd })
        }
        TICK => {
            let tick = u32::from_le_bytes(body.get(..4)?.try_into().ok()?);
            let n = *body.get(4)? as usize;
            let mut rest = &body[5..];
            let mut cmds = Vec::with_capacity(n);
            for _ in 0..n {
                let (c, r) = PlayerCommand::read(rest)?;
                cmds.push(c);
                rest = r;
            }
            Some(Frame::Tick { tick, cmds })
        }
        _ => None,
    }
}

pub fn write_frame(w: &mut impl Write, f: &Frame) -> io::Result<()> {
    w.write_all(&encode(f))
}

/// Read one frame (blocking). An unknown kind or a body that does not parse is an error: the connection is not to be trusted after it.
pub fn read_frame(r: &mut impl Read) -> io::Result<Frame> {
    let mut len = [0u8; 4];
    r.read_exact(&mut len)?;
    let n = u32::from_le_bytes(len) as usize;
    if n == 0 || n > MAX_FRAME {
        return Err(io::Error::new(io::ErrorKind::InvalidData, format!("frame of {n} bytes")));
    }
    let mut buf = vec![0u8; n];
    r.read_exact(&mut buf)?;
    decode(buf[0], &buf[1..]).ok_or_else(|| io::Error::new(io::ErrorKind::InvalidData, "bad frame"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::msg::Control;

    #[test]
    fn frames_round_trip() {
        let c = PlayerCommand {
            player: 2,
            seq: 9,
            throttle: -5,
            strafe: 3,
            leg_turn: 1,
            torso_turn: -300,
            torso_pitch: 40,
            buttons: 0b1011,
            weapon: 2,
            eye: [1, -2, 3],
        };
        let frames = [
            Frame::Control(Control::Ready { ready: true }),
            Frame::Cmd { tick: 77, cmd: c },
            Frame::Tick { tick: 78, cmds: vec![c, PlayerCommand { player: 1, ..c }] },
        ];
        let mut bytes = Vec::new();
        for f in &frames {
            write_frame(&mut bytes, f).unwrap();
        }
        let mut r = &bytes[..];
        for f in &frames {
            assert_eq!(&read_frame(&mut r).unwrap(), f);
        }
        // nonsense is refused, not trusted
        assert!(read_frame(&mut &[0u8, 0, 0, 0][..]).is_err());
        assert!(read_frame(&mut &[2u8, 0, 0, 0, 9, 9][..]).is_err());
    }
}
