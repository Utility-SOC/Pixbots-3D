//! Transport seam. Single-player runs the server end and the client end in one process over in-memory channels; a
//! network transport (renet, see docs/archive/RESEARCH.md) later implements the same two traits with no change to the sim.

use crate::command::PlayerCommand;
use crate::world::Snapshot;
use std::sync::mpsc::{channel, Receiver, Sender};

pub trait ClientTransport {
    fn send_command(&mut self, c: PlayerCommand);
    /// Newest snapshot waiting, dropping older ones.
    fn latest_snapshot(&mut self) -> Option<Snapshot>;
}

pub trait ServerTransport {
    fn drain_commands(&mut self, out: &mut Vec<PlayerCommand>);
    fn send_snapshot(&mut self, s: Snapshot);
}

pub struct LocalClient {
    cmd_tx: Sender<PlayerCommand>,
    snap_rx: Receiver<Snapshot>,
}

pub struct LocalServer {
    cmd_rx: Receiver<PlayerCommand>,
    snap_tx: Sender<Snapshot>,
}

pub fn local_pair() -> (LocalServer, LocalClient) {
    let (cmd_tx, cmd_rx) = channel();
    let (snap_tx, snap_rx) = channel();
    (LocalServer { cmd_rx, snap_tx }, LocalClient { cmd_tx, snap_rx })
}

impl ClientTransport for LocalClient {
    fn send_command(&mut self, c: PlayerCommand) {
        let _ = self.cmd_tx.send(c);
    }
    fn latest_snapshot(&mut self) -> Option<Snapshot> {
        let mut last = None;
        while let Ok(s) = self.snap_rx.try_recv() {
            last = Some(s);
        }
        last
    }
}

impl ServerTransport for LocalServer {
    fn drain_commands(&mut self, out: &mut Vec<PlayerCommand>) {
        while let Ok(c) = self.cmd_rx.try_recv() {
            out.push(c);
        }
    }
    fn send_snapshot(&mut self, s: Snapshot) {
        let _ = self.snap_tx.send(s);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::world::World;

    #[test]
    fn client_commands_reach_the_server_and_snapshots_come_back() {
        let (mut server, mut client) = local_pair();
        let mut world = World::new(1, 1);
        let mut buf = Vec::new();
        for s in 1..=30u32 {
            client.send_command(PlayerCommand { player: 0, seq: s, throttle: 127, ..Default::default() });
            buf.clear();
            server.drain_commands(&mut buf);
            world.tick(&buf);
            server.send_snapshot(world.snapshot());
        }
        let snap = client.latest_snapshot().unwrap();
        assert_eq!(snap.tick, 30);
        assert!(snap.mechs[0].pos[2] < 0.0);
    }
}
