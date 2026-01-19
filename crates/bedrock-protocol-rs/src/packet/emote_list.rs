//! Emote list packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/EmoteListPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/EmoteListPacket.java
//!
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v407/serializer/EmoteListSerializer_v407.java
//!
//! Packet ID: 152
//!
//! Tier 2 packet: Requires manual implementation for UUID array serialization.
//! Introduced in v407.

use bytes::{Bytes, BytesMut};
use uuid::Uuid;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 152
///
/// Sent to synchronize the list of emotes a player has unlocked.
/// The server sends this after login to tell the client which emotes are available.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/EmoteListPacket.java
#[derive(Debug, Clone, Default)]
pub struct EmoteListPacket {
    /// The runtime entity ID of the player
    pub runtime_entity_id: u64,

    /// List of emote piece IDs (UUIDs) the player has unlocked
    pub piece_ids: Vec<Uuid>,
}

impl EmoteListPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 152;

    /// Create a new EmoteListPacket
    pub fn new(runtime_entity_id: u64) -> Self {
        Self {
            runtime_entity_id,
            piece_ids: Vec::new(),
        }
    }

    /// Create an EmoteListPacket with emote IDs
    pub fn with_emotes(runtime_entity_id: u64, piece_ids: Vec<Uuid>) -> Self {
        Self {
            runtime_entity_id,
            piece_ids,
        }
    }
}

impl BedrockPacket for EmoteListPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::EmoteList
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for EmoteListPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Runtime entity ID as unsigned VarLong
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // Array of UUIDs: length as unsigned VarInt, then each UUID
        buf.write_unsigned_var_int(self.piece_ids.len() as u32);
        for uuid in &self.piece_ids {
            buf.write_uuid(uuid);
        }

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Runtime entity ID as unsigned VarLong
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        // Array of UUIDs: length as unsigned VarInt, then each UUID
        let count = buf.read_unsigned_var_int()? as usize;
        let mut piece_ids = Vec::with_capacity(count);
        for _ in 0..count {
            piece_ids.push(buf.read_uuid()?);
        }

        Ok(Self {
            runtime_entity_id,
            piece_ids,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty() {
        let original = EmoteListPacket::new(12345);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EmoteListPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert!(decoded.piece_ids.is_empty());
    }

    #[test]
    fn test_roundtrip_with_emotes() {
        let uuid1 = Uuid::new_v4();
        let uuid2 = Uuid::new_v4();
        let uuid3 = Uuid::new_v4();

        let original = EmoteListPacket::with_emotes(67890, vec![uuid1, uuid2, uuid3]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EmoteListPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.runtime_entity_id, 67890);
        assert_eq!(decoded.piece_ids.len(), 3);
        assert_eq!(decoded.piece_ids[0], uuid1);
        assert_eq!(decoded.piece_ids[1], uuid2);
        assert_eq!(decoded.piece_ids[2], uuid3);
    }

    #[test]
    fn test_uuid_roundtrip() {
        // Test specific UUID to ensure bit ordering is correct
        let uuid = Uuid::parse_str("550e8400-e29b-41d4-a716-446655440000").unwrap();
        let original = EmoteListPacket::with_emotes(1, vec![uuid]);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = EmoteListPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.piece_ids[0], uuid);
    }
}
