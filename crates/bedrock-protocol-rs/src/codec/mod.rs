//! Codec system for packet serialization with version inheritance
//!
//! This module provides the core codec infrastructure that mirrors CloudburstMC/Protocol.
//!
//! ## Architecture
//!
//! - `BedrockCodec`: Immutable codec with packet definitions for a specific version
//! - `BedrockCodecBuilder`: Builder for creating/modifying codecs
//! - `BedrockPacketSerializer`: Trait for packet serialization
//! - `BedrockCodecHelper`: Helper for common serialization operations
//!
//! ## Version Inheritance
//!
//! New versions inherit from previous versions, only overriding changed serializers:
//!
//! ```ignore
//! lazy_static! {
//!     pub static ref V291: BedrockCodec = v291::codec();
//!     pub static ref V859: BedrockCodec = BedrockCodec::from_base(&V291, 859)
//!         .update_serializer::<AnimatePacket, _>(AnimateSerializer_v859)
//!         .build();
//! }
//! ```
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/codec/

mod bedrock_codec;
mod helper;
mod serializer;

pub mod v291;
pub mod v859;

pub use bedrock_codec::{BedrockCodec, BedrockCodecBuilder, PacketDefinition, PacketRecipient};
pub use helper::BedrockCodecHelper;
pub use serializer::{BedrockPacketSerializer, VersionedSerializer};

// Version codecs
use lazy_static::lazy_static;

lazy_static! {
    /// Protocol version 291 (Minecraft 1.7.0)
    pub static ref CODEC_V291: BedrockCodec = v291::create_codec();

    /// Protocol version 859 (Minecraft 1.21.120)
    pub static ref CODEC_V859: BedrockCodec = v859::create_codec(&CODEC_V291);
}
