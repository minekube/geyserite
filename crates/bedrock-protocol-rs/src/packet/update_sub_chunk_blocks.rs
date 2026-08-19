//! Update sub-chunk blocks packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateSubChunkBlocksPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateSubChunkBlocksPacket.java
//!
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v465/serializer/UpdateSubChunkBlocksSerializer_v465.java
//! Data type: org/cloudburstmc/protocol/bedrock/data/BlockChangeEntry.java
//!
//! Packet ID: 172 (added in protocol v465 / Bedrock_v465.java - PacketRecipient.CLIENT only)
//!
//! Tier 2 packet: array-of-struct fields with block position + VarInt packing,
//! same style as [`crate::packet::UpdateBlockPacket`] but batching many block
//! changes within one sub-chunk into a single packet. Used by Geyser to replace
//! sending one `UpdateBlockPacket` per changed block for multi-block updates
//! (`ClientboundSectionBlocksUpdatePacket` on the Java side).
//!
//! There has been only one serializer version (v465) since this packet was
//! added, so there is a single wire format to round-trip test.

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// `BlockChangeEntry.MessageType` - controls how the client reconciles this
/// block change against any in-flight block-entity "message" (used for
/// bell/respawn-anchor style effects). Geyser always sends `None` for
/// multi-block updates.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/BlockChangeEntry.java (MessageType)
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum BlockChangeMessageType {
    #[default]
    None = 0,
    Create = 1,
    Destroy = 2,
}

impl BlockChangeMessageType {
    fn from_ordinal(ordinal: u32) -> Result<Self, ProtocolError> {
        match ordinal {
            0 => Ok(Self::None),
            1 => Ok(Self::Create),
            2 => Ok(Self::Destroy),
            other => Err(ProtocolError::DeserializeError(format!(
                "Invalid BlockChangeEntry.MessageType ordinal: {other}"
            ))),
        }
    }
}

/// A single block change within an [`UpdateSubChunkBlocksPacket`].
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/BlockChangeEntry.java
#[derive(Debug, Clone, Copy, Default)]
pub struct SubChunkBlockChangeEntry {
    /// Absolute block position (world coordinates, not local to the sub-chunk).
    pub position_x: i32,
    pub position_y: i32,
    pub position_z: i32,

    /// Bedrock block definition runtime ID for the new block state.
    pub runtime_id: u32,

    /// Bitfield of [`crate::packet::UpdateBlockFlag`] bits (same flag semantics
    /// as `UpdateBlockPacket`, e.g. `FLAG_ALL` = Neighbors | Network).
    pub update_flags: u32,

    /// Entity ID associated with a block-entity "message" (e.g. respawn anchor
    /// charging). Geyser always sends `-1` (no associated entity), which is
    /// deliberately written as an *unsigned* VarLong (not zigzag) per the Java
    /// serializer - the bit pattern of `-1i64` round-trips correctly either way.
    pub message_entity_id: i64,

    /// See [`BlockChangeMessageType`].
    pub message_type: BlockChangeMessageType,
}

impl SubChunkBlockChangeEntry {
    pub fn new(x: i32, y: i32, z: i32, runtime_id: u32, update_flags: u32) -> Self {
        Self {
            position_x: x,
            position_y: y,
            position_z: z,
            runtime_id,
            update_flags,
            message_entity_id: -1,
            message_type: BlockChangeMessageType::None,
        }
    }
}

/// Packet ID: 172
///
/// Sent to update multiple blocks within a single sub-chunk in one packet,
/// replacing many individual `UpdateBlockPacket`s.
///
/// `standard_blocks` carries the main block layer (layer 0) changes;
/// `extra_blocks` carries layer-1 (liquid/waterlogging) changes for the same
/// positions, matching how Geyser's `JavaSectionBlocksUpdateTranslator` splits
/// them.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateSubChunkBlocksPacket.java
#[derive(Debug, Clone, Default)]
pub struct UpdateSubChunkBlocksPacket {
    /// Origin of the sub-chunk this update belongs to, in block coordinates
    /// (i.e. section coordinates shifted left by 4). Not required to be set
    /// for the entries to apply correctly (each entry carries its own
    /// absolute position), but Geyser always sets it to the sub-chunk origin.
    pub position_x: i32,
    pub position_y: i32,
    pub position_z: i32,

    pub standard_blocks: Vec<SubChunkBlockChangeEntry>,
    pub extra_blocks: Vec<SubChunkBlockChangeEntry>,
}

impl UpdateSubChunkBlocksPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 172;

    fn write_block_position(buf: &mut BytesMut, x: i32, y: i32, z: i32) {
        buf.write_var_int(x);
        buf.write_unsigned_var_int(y as u32);
        buf.write_var_int(z);
    }

    fn read_block_position(buf: &mut Bytes) -> Result<(i32, i32, i32), ProtocolError> {
        let x = buf.read_var_int()?;
        let y = buf.read_unsigned_var_int()? as i32;
        let z = buf.read_var_int()?;
        Ok((x, y, z))
    }

    fn write_entry(buf: &mut BytesMut, entry: &SubChunkBlockChangeEntry) {
        Self::write_block_position(buf, entry.position_x, entry.position_y, entry.position_z);
        buf.write_unsigned_var_int(entry.runtime_id);
        buf.write_unsigned_var_int(entry.update_flags);
        buf.write_unsigned_var_long(entry.message_entity_id as u64);
        buf.write_unsigned_var_int(entry.message_type as u32);
    }

    fn read_entry(buf: &mut Bytes) -> Result<SubChunkBlockChangeEntry, ProtocolError> {
        let (position_x, position_y, position_z) = Self::read_block_position(buf)?;
        let runtime_id = buf.read_unsigned_var_int()?;
        let update_flags = buf.read_unsigned_var_int()?;
        let message_entity_id = buf.read_unsigned_var_long()? as i64;
        let message_type = BlockChangeMessageType::from_ordinal(buf.read_unsigned_var_int()?)?;

        Ok(SubChunkBlockChangeEntry {
            position_x,
            position_y,
            position_z,
            runtime_id,
            update_flags,
            message_entity_id,
            message_type,
        })
    }

    fn write_array(buf: &mut BytesMut, entries: &[SubChunkBlockChangeEntry]) {
        buf.write_unsigned_var_int(entries.len() as u32);
        for entry in entries {
            Self::write_entry(buf, entry);
        }
    }

    fn read_array(buf: &mut Bytes) -> Result<Vec<SubChunkBlockChangeEntry>, ProtocolError> {
        let count = buf.read_unsigned_var_int()?;
        let mut entries = Vec::with_capacity(count as usize);
        for _ in 0..count {
            entries.push(Self::read_entry(buf)?);
        }
        Ok(entries)
    }
}

impl BedrockPacket for UpdateSubChunkBlocksPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::UpdateSubChunkBlocks
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for UpdateSubChunkBlocksPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: single wire format since this packet was added in v465.
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        Self::write_block_position(buf, self.position_x, self.position_y, self.position_z);
        Self::write_array(buf, &self.standard_blocks);
        Self::write_array(buf, &self.extra_blocks);
        Ok(())
    }

    // Version parameter unused: single wire format since this packet was added in v465.
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let (position_x, position_y, position_z) = Self::read_block_position(buf)?;
        let standard_blocks = Self::read_array(buf)?;
        let extra_blocks = Self::read_array(buf)?;

        Ok(Self {
            position_x,
            position_y,
            position_z,
            standard_blocks,
            extra_blocks,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_basic() {
        let mut original = UpdateSubChunkBlocksPacket {
            position_x: 16,
            position_y: 64,
            position_z: -32,
            standard_blocks: vec![
                SubChunkBlockChangeEntry::new(17, 65, -31, 123, 0b11),
                SubChunkBlockChangeEntry::new(18, 66, -30, 456, 0b11),
            ],
            extra_blocks: vec![SubChunkBlockChangeEntry::new(17, 65, -31, 9, 0)],
        };
        // Exercise a non-default message type/entity id too.
        original.standard_blocks[1].message_type = BlockChangeMessageType::Create;
        original.standard_blocks[1].message_entity_id = 42;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateSubChunkBlocksPacket::deserialize(&mut read_buf, 2168).unwrap();

        assert_eq!(decoded.position_x, 16);
        assert_eq!(decoded.position_y, 64);
        assert_eq!(decoded.position_z, -32);
        assert_eq!(decoded.standard_blocks.len(), 2);
        assert_eq!(decoded.standard_blocks[0].position_x, 17);
        assert_eq!(decoded.standard_blocks[0].runtime_id, 123);
        assert_eq!(decoded.standard_blocks[0].update_flags, 0b11);
        assert_eq!(decoded.standard_blocks[0].message_entity_id, -1);
        assert_eq!(decoded.standard_blocks[0].message_type, BlockChangeMessageType::None);
        assert_eq!(decoded.standard_blocks[1].message_type, BlockChangeMessageType::Create);
        assert_eq!(decoded.standard_blocks[1].message_entity_id, 42);
        assert_eq!(decoded.extra_blocks.len(), 1);
        assert_eq!(decoded.extra_blocks[0].runtime_id, 9);
        assert_eq!(decoded.extra_blocks[0].update_flags, 0);
    }

    #[test]
    fn test_roundtrip_empty_arrays() {
        // Empty extra_blocks is the common case (no waterlogging change).
        let original = UpdateSubChunkBlocksPacket {
            position_x: 0,
            position_y: -64,
            position_z: 0,
            standard_blocks: vec![SubChunkBlockChangeEntry::new(1, -63, 1, 7, 0b11)],
            extra_blocks: vec![],
        };

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateSubChunkBlocksPacket::deserialize(&mut read_buf, 2168).unwrap();

        assert_eq!(decoded.standard_blocks.len(), 1);
        assert!(decoded.extra_blocks.is_empty());
    }

    #[test]
    fn test_roundtrip_fully_empty() {
        let original = UpdateSubChunkBlocksPacket::default();

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateSubChunkBlocksPacket::deserialize(&mut read_buf, 2168).unwrap();

        assert_eq!(decoded.position_x, 0);
        assert!(decoded.standard_blocks.is_empty());
        assert!(decoded.extra_blocks.is_empty());
    }

    #[test]
    fn test_message_entity_id_negative_one_roundtrips_as_unsigned() {
        // Java writes -1L via writeUnsignedLong (not zigzag). Confirm our
        // write_unsigned_var_long/read_unsigned_var_long round-trip preserves
        // the bit pattern through the u64 cast, matching Java's semantics.
        let entry = SubChunkBlockChangeEntry::new(0, 0, 0, 0, 0);
        assert_eq!(entry.message_entity_id, -1);

        let mut buf = BytesMut::new();
        UpdateSubChunkBlocksPacket::write_entry(&mut buf, &entry);

        let mut read_buf = buf.freeze();
        let decoded = UpdateSubChunkBlocksPacket::read_entry(&mut read_buf).unwrap();
        assert_eq!(decoded.message_entity_id, -1);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(UpdateSubChunkBlocksPacket::packet_id(), 172);
    }
}
