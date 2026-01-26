//! ProtoCodec compatibility layer
//!
//! This module provides ProtoCodec implementations for bedrock-protocol-rs packets,
//! enabling them to be used with the legacy bedrockrs_proto transport layer.
//!
//! Enable with the `proto-codec` feature:
//! ```toml
//! bedrock-protocol-rs = { path = "...", features = ["proto-codec"] }
//! ```

use bedrockrs_proto_core::error::ProtoCodecError;
use bedrockrs_proto_core::ProtoCodec;
use bytes::{Bytes, BytesMut};
use std::io::Cursor;

use crate::packet::VersionedPacket;

/// Default protocol version for ProtoCodec serialization
/// This is v898 which is the current protocol version
pub const DEFAULT_PROTOCOL_VERSION: i32 = 898;

// ============================================================================
// TextPacket ProtoCodec implementation
// ============================================================================

use crate::packet::TextPacket;

impl ProtoCodec for TextPacket {
    fn proto_serialize(&self, stream: &mut Vec<u8>) -> Result<(), ProtoCodecError> {
        let mut buf = BytesMut::new();
        self.serialize(&mut buf, DEFAULT_PROTOCOL_VERSION)
            .map_err(|e| ProtoCodecError::IOError(std::io::Error::new(
                std::io::ErrorKind::Other,
                e.to_string(),
            )))?;
        stream.extend_from_slice(&buf);
        Ok(())
    }

    fn proto_deserialize(stream: &mut Cursor<&[u8]>) -> Result<Self, ProtoCodecError> {
        let pos = stream.position() as usize;
        let remaining = &stream.get_ref()[pos..];
        let mut bytes = Bytes::copy_from_slice(remaining);
        let packet = TextPacket::deserialize(&mut bytes, DEFAULT_PROTOCOL_VERSION)
            .map_err(|e| ProtoCodecError::IOError(std::io::Error::new(
                std::io::ErrorKind::Other,
                e.to_string(),
            )))?;
        // Advance the cursor by the amount consumed
        let consumed = remaining.len() - bytes.len();
        stream.set_position((pos + consumed) as u64);
        Ok(packet)
    }

    fn get_size_prediction(&self) -> usize {
        // Estimate size: type(1) + localize(1) + strings with varint lengths
        1 + 1
            + 4 + self.source_name.len()
            + 4 + self.message.len()
            + 4 + self.parameters.iter().map(|s| 4 + s.len()).sum::<usize>()
            + 4 + self.xuid.len()
            + 4 + self.platform_chat_id.len()
            + 4 + self.filtered_message.len()
    }
}

// ============================================================================
// GamePacket trait implementation (required by gamepackets! macro)
// ============================================================================

use bedrockrs_proto_core::GamePacket;

impl GamePacket for TextPacket {
    const ID: u16 = 9;
    const COMPRESS: bool = true;
    const ENCRYPT: bool = true;
}
