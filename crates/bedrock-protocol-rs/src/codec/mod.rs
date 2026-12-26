//! What every version of the protocol consists of
//!
//! A packet struct knows its fields in all versions. This module knows the rest: which packets a
//! version has, with which id and in which direction ([`packets`]), and the versions themselves
//! ([`versions`]).

mod bedrock_codec;
mod packets;
mod versions;

pub use bedrock_codec::{BedrockCodec, PacketDefinition, PacketRecipient};
pub use packets::{packet_name, packet_recipient};
pub use versions::{codec, codecs, has_codec};
