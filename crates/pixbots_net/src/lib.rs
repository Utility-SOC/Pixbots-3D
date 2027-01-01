//! LAN play (the user, 2026-11-29: "LAN/Multiplayer with server/client/lobby server"; "server runners will be able to set
//! league/displacement budgets").
//!
//! The sim is deterministic, so a game is played in **lockstep with the server keeping time**: every client sends one command for each
//! tick it runs; the server, 60 times a second, takes one waiting command a player and sends everyone the commands of every player; each client and the server run the very same
//! world on them. Only commands cross the wire (a few bytes a player a tick). The server's own world is the authority: clients report a
//! state hash now and then, and a mismatch is reported as a desync. The server also decides the winner (the last bot standing).
//!
//! - [`server`]: the game server (`pixbots --server`): seats players, checks each bot against the league's rarity and the displacement
//!   budget the server runner set, starts the match when everyone is ready, keeps time, and answers LAN discovery.
//! - [`client`]: what the game uses to join.
//! - [`lobby`]: the lobby server (`pixbots --lobby-server`): the list of game servers that registered with it, for the server browser. The
//!   user's VPS is meant to run only this; any group can run their own.
//! - [`discover`]: finding game servers on the LAN without a lobby (a UDP broadcast).
//! - [`setup`]: the world every side builds from the seats (it must be the same everywhere).

pub mod client;
pub mod discover;
pub mod host;
pub mod lobby;
pub mod msg;
pub mod server;
pub mod setup;
pub mod wire;

/// The wire protocol. It changes only when an older game could not follow a newer one at all.
/// (4, 2027-01-01: the sim's own maths and new part layouts; a version 3 game would join and drift apart.
/// 5, the same day: drones go after vehicles, every vehicle has a number of its own.
/// 6, the same day: a Ram Plate crushes what it lands on, parts are raised.
/// 7, the same day: vampiric shots mend the bot that fired them.)
pub const NET_VERSION: u32 = 7;
/// What this game can also do, told to the server on joining (`msg::Control::Hello`): 1 = plays a host's changed mode rules and custom modes.
/// A host asks for it only when its match needs it, so games a release apart still play together.
pub const NET_FEATURES: u32 = 1;
/// The game server's TCP port, the lobby's, and the UDP port servers listen on for LAN discovery.
pub const GAME_PORT: u16 = 47810;
pub const LOBBY_PORT: u16 = 47800;
pub const DISCOVERY_PORT: u16 = 47811;
