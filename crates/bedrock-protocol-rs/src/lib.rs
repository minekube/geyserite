// Allow Java-style naming for serializers (e.g., TextSerializer_v291)
// This matches CloudburstMC/Protocol naming for easier cross-referencing
#![allow(non_camel_case_types)]

//! Bedrock Protocol - Rust port of CloudburstMC/Protocol
//!
//! - [`packet`]: the packets, each with its fields in every version
//! - [`codec`]: which packets a version has, with ids and directions
//! - [`wire`]: how single fields are written
//! - [`network`]: connections, encryption and batches
//!
//! Ported from: CloudburstMC/Protocol (bedrock-codec)
//! Link: https://github.com/CloudburstMC/Protocol

pub mod codec;
pub mod network;
pub mod packet;
pub mod types;
pub mod wire;

// Re-exports for convenience
pub use codec::{BedrockCodec, PacketDefinition, PacketRecipient};
pub use network::{Connection, ConnectionError, Gamemode, Listener, Motd, PacketCodec};
pub use packet::{BedrockPacket, VersionedPacket};

// Re-export the derive macro
pub use bedrock_protocol_macros::BedrockPacket as DeriveBedrockPacket;
