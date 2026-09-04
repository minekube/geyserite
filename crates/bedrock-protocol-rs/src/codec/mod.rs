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
pub mod v924;
pub mod v944;
pub mod v975;
pub mod v1001;
pub mod v2168;
pub mod v2169;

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

    /// Protocol version 924 (Minecraft 1.26.0) - see `v924` module docs for the
    /// known gap between this codec identity and full Bedrock_v924.java parity.
    pub static ref CODEC_V924: BedrockCodec = v924::create_codec(&CODEC_V859);

    /// Protocol version 944 (Minecraft 1.26.10) - see `v944` module docs for the
    /// known gap between this codec identity and full Bedrock_v944.java parity.
    pub static ref CODEC_V944: BedrockCodec = v944::create_codec(&CODEC_V924);

    /// Protocol version 975 (Minecraft 1.26.20) - see `v975` module docs for the
    /// known gap between this codec identity and full Bedrock_v975.java parity.
    pub static ref CODEC_V975: BedrockCodec = v975::create_codec(&CODEC_V944);

    /// Protocol version 1001 (Minecraft 1.26.30) - see `v1001` module docs for the
    /// known gap between this codec identity and full Bedrock_v1001.java parity.
    pub static ref CODEC_V1001: BedrockCodec = v1001::create_codec(&CODEC_V975);

    /// Protocol version 2168 (Minecraft 1.26.44, folds in the `_hotfix4` revision)
    /// - see `v2168` module docs for the known gap between this codec identity
    /// and full Bedrock_v2168.java/Bedrock_v2168_hotfix4.java parity. This is
    /// the last version in Protocol's previously-tracked gap.
    pub static ref CODEC_V2168: BedrockCodec = v2168::create_codec(&CODEC_V1001);

    /// Protocol version 2169 (Minecraft 1.26.45). Cloudburst's v2169 codec
    /// deliberately inherits every packet serializer and helper from v2168;
    /// only the negotiated protocol and advertised game version change.
    pub static ref CODEC_V2169: BedrockCodec = v2169::create_codec(&CODEC_V2168);
}
