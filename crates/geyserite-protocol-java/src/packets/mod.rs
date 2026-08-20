//! Java Edition packet definitions
//!
//! Ported from: org/geysermc/mcprotocollib/protocol/packet/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib/protocol/packet
//!
//! Packets are organized by protocol state and direction:
//! - clientbound: Server → Client (Game state)
//! - serverbound: Client → Server (Game state)
//! - login: Login state packets
//! - handshake: Handshake state packets

pub mod common;
pub mod clientbound;
pub mod serverbound;
pub mod login;
pub mod handshake;

pub use common::*;
pub use clientbound::*;
pub use serverbound::*;
pub use login::*;
pub use handshake::*;
