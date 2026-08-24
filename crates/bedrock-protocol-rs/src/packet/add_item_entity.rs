//! AddItemEntityPacket - spawns a dropped item in the world
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AddItemEntityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AddItemEntityPacket.java
//!
//! Serializers: v291 (unchanged since; the item field's own wire format still depends on the
//! negotiated version via the generic `helper.writeItem`/`readItem` - see
//! `ItemData::serialize_item`/`deserialize_item`)
//!
//! Packet ID: 15

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use crate::packet::inventory_content::ItemData;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{EntityDataMap, ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 15
///
/// Spawns a dropped item entity in the world.
/// Used when items are dropped by players or dispensed by blocks.
#[derive(Debug, Clone, Default)]
pub struct AddItemEntityPacket {
    /// Unique entity ID (persistent across chunks)
    pub unique_entity_id: i64,
    /// Runtime entity ID (session-specific)
    pub runtime_entity_id: u64,
    /// The item being dropped
    pub item_in_hand: ItemData,
    /// Position of the dropped item
    pub position: (f32, f32, f32),
    /// Velocity/motion of the dropped item
    pub motion: (f32, f32, f32),
    /// Entity metadata (EntityDataMap)
    pub metadata: EntityDataMap,
    /// Whether the item came from fishing
    pub from_fishing: bool,
}

impl AddItemEntityPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 15;

    /// Create a new AddItemEntityPacket
    pub fn new(unique_entity_id: i64, runtime_entity_id: u64, item: ItemData) -> Self {
        Self {
            unique_entity_id,
            runtime_entity_id,
            item_in_hand: item,
            position: (0.0, 0.0, 0.0),
            motion: (0.0, 0.0, 0.0),
            metadata: EntityDataMap::default(),
            from_fishing: false,
        }
    }

    /// Set the position
    pub fn with_position(mut self, x: f32, y: f32, z: f32) -> Self {
        self.position = (x, y, z);
        self
    }

    /// Set the motion
    pub fn with_motion(mut self, x: f32, y: f32, z: f32) -> Self {
        self.motion = (x, y, z);
        self
    }
}

impl BedrockPacket for AddItemEntityPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for AddItemEntityPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Unique entity ID (signed VarLong)
        buf.write_var_long(self.unique_entity_id);
        // Runtime entity ID (unsigned VarLong)
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // Item data - AddItemEntitySerializer_v291 (unchanged since v291) calls the generic
        // `helper.writeItem`, whose own wire format is version-dependent - see
        // `ItemData::serialize_item`.
        self.item_in_hand.serialize_item(buf, version)?;

        // Position (Vector3f)
        buf.put_f32_le(self.position.0);
        buf.put_f32_le(self.position.1);
        buf.put_f32_le(self.position.2);

        // Motion (Vector3f)
        buf.put_f32_le(self.motion.0);
        buf.put_f32_le(self.motion.1);
        buf.put_f32_le(self.motion.2);

        // Metadata (EntityDataMap)
        self.metadata.serialize(buf, version);

        // From fishing flag
        buf.put_u8(if self.from_fishing { 1 } else { 0 });

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Unique entity ID (signed VarLong)
        let unique_entity_id = buf.read_var_long()?;
        // Runtime entity ID (unsigned VarLong)
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        // Item data - see the matching comment in `serialize` above.
        let item_in_hand = ItemData::deserialize_item(buf, version)?;

        // Position (Vector3f)
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let position = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());

        // Motion (Vector3f)
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let motion = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());

        // Metadata (EntityDataMap)
        let metadata = EntityDataMap::deserialize(buf, version)?;

        // From fishing flag
        if buf.remaining() < 1 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let from_fishing = buf.get_u8() != 0;

        Ok(Self {
            unique_entity_id,
            runtime_entity_id,
            item_in_hand,
            position,
            motion,
            metadata,
            from_fishing,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip() {
        let item = ItemData {
            runtime_id: 1,
            damage: 0,
            count: 64,
            net_id: 0,
            using_net_id: false,
            nbt_data: vec![],
            can_place: vec![],
            can_break: vec![],
            block_runtime_id: 0,
            blocking_ticks: 0,
            has_blocking_ticks: false,
        };

        let packet = AddItemEntityPacket::new(12345, 67890, item)
            .with_position(100.0, 64.0, 200.0)
            .with_motion(0.1, 0.2, 0.3);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddItemEntityPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.unique_entity_id, 12345);
        assert_eq!(decoded.runtime_entity_id, 67890);
        assert_eq!(decoded.item_in_hand.runtime_id, 1);
        assert_eq!(decoded.item_in_hand.count, 64);
        assert_eq!(decoded.position, (100.0, 64.0, 200.0));
        assert!((decoded.motion.0 - 0.1).abs() < 0.001);
        assert!(!decoded.from_fishing);
    }

    #[test]
    fn test_air_item() {
        let packet = AddItemEntityPacket::new(1, 1, ItemData::air());

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddItemEntityPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.item_in_hand.is_air());
    }

    #[test]
    fn test_from_fishing() {
        let mut packet = AddItemEntityPacket::new(1, 1, ItemData::air());
        packet.from_fishing = true;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddItemEntityPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.from_fishing);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(AddItemEntityPacket::PACKET_ID, 15);
        assert_eq!(AddItemEntityPacket::packet_id(), 15);
    }
}
