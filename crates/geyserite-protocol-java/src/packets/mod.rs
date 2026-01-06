//! Java Edition packet definitions
//!
//! Based on MCProtocolLib packet definitions.
//! Reference: https://github.com/GeyserMC/MCProtocolLib
//!
//! Packets are organized by protocol state and direction:
//! - clientbound: Server → Client
//! - serverbound: Client → Server

pub mod clientbound;
pub mod serverbound;

pub use clientbound::*;
pub use serverbound::*;
