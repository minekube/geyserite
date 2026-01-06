// Allow Java-style naming for serializers (e.g., TextSerializer_v291)
// This matches CloudburstMC/Protocol naming for easier cross-referencing
#![allow(non_camel_case_types)]

//! Bedrock Protocol - Rust port of CloudburstMC/Protocol
//!
//! This crate provides a Bedrock Edition protocol implementation following the same
//! architecture as CloudburstMC/Protocol (Java), with version inheritance support.
//!
//! ## Architecture
//!
//! - **Packets**: Plain data structs (no serialization logic)
//! - **Serializers**: Separate structs implementing `BedrockPacketSerializer<T>`
//! - **Codec**: `BedrockCodec` with builder pattern for version inheritance
//!
//! ## Version Inheritance
//!
//! ```ignore
//! // v859 inherits from v844, only overriding changed serializers
//! lazy_static! {
//!     pub static ref CODEC_V859: BedrockCodec = BedrockCodec::from_base(&CODEC_V844, 859)
//!         .minecraft_version("1.21.120")
//!         .update_serializer::<AnimatePacket>(AnimateSerializer_v859)
//!         .build();
//! }
//! ```
//!
//! Ported from: CloudburstMC/Protocol (bedrock-codec)
//! Link: https://github.com/CloudburstMC/Protocol

pub mod codec;
pub mod packet;
pub mod types;

// ProtoCodec compatibility module (when proto-codec feature is enabled)
#[cfg(feature = "proto-codec")]
pub mod proto_codec_compat;

// Re-exports for convenience
pub use codec::{
    BedrockCodec, BedrockCodecBuilder, BedrockCodecHelper, BedrockPacketSerializer,
    PacketDefinition, PacketRecipient,
};
pub use packet::{BedrockPacket, VersionedPacket};

// Re-export the derive macro
pub use bedrock_protocol_macros::BedrockPacket as DeriveBedrockPacket;

/// Protocol version constants
pub mod versions {
    /// Protocol version 291 (Minecraft 1.7.0) - Base version
    pub const V291: i32 = 291;
    /// Protocol version 859 (Minecraft 1.21.120)
    pub const V859: i32 = 859;
}
