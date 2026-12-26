//! Java Edition protocol implementation
//!
//! This crate implements the Java Edition protocol for connecting
//! to Java servers, following MCProtocolLib's codec architecture.
//!
//! Ported from: org/geysermc/mcprotocollib/
//! Link: https://github.com/GeyserMC/MCProtocolLib/tree/master/protocol/src/main/java/org/geysermc/mcprotocollib
//!
//! ## Architecture
//!
//! The protocol follows MCProtocolLib's codec architecture:
//!
//! - `MinecraftPacket` trait: Packets implement serialize/deserialize only (no packet IDs)
//! - `PacketRegistry`: Maps packet IDs ↔ types for a specific protocol state
//! - `ProtocolCodec`: Version-specific codec with state-based registries
//! - `MinecraftCodec`: The actual codec definition for a protocol version
//!
//! Packet IDs are determined by registration order in the codec, not stored in packets.

pub mod client;
pub mod client_login;
pub mod codec;
pub mod crypt;
pub mod data;
pub mod error;
mod inflate;
pub mod interner;
#[cfg(test)]
mod java_vectors;
pub mod memory;
pub mod minecraft_codec;
pub mod nesting;
pub mod packet;
pub mod packets;
pub mod protocol_codec;
pub mod registry;
pub mod state;

pub use client::{JavaClient, JavaClientSender, recv_raw_standalone};
pub use codec::PacketCodec;
pub use data::Effect;
pub use error::JavaProtocolError;
pub use minecraft_codec::MINECRAFT_CODEC;
pub use packets::clientbound::*;
pub use packets::serverbound::*;
pub use protocol_codec::ProtocolCodec;
pub use registry::{MinecraftPacket, MinecraftPacketRegistryBuilder, PacketRegistry};
pub use state::ProtocolState;
