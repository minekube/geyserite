//! Mob equipment packet
//!
//! Sends equipment (held item) information for an entity.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MobEquipmentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MobEquipmentPacket.java
//!
//! Serializers: v291
//!
//! Packet ID: 31

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::inventory_content::ItemData;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 31
///
/// Sends equipment (held item) information for an entity.
/// Used to sync what item a mob or player is holding.
///
/// ## Version History
/// - v291: Initial version
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/MobEquipmentPacket.java
#[derive(Debug, Clone, Default)]
pub struct MobEquipmentPacket {
    /// Runtime entity ID of the mob
    pub runtime_entity_id: u64,
    /// The item being held
    pub item: ItemData,
    /// Slot in the inventory where the item is
    pub inventory_slot: u8,
    /// Hotbar slot (0-8)
    pub hotbar_slot: u8,
    /// Container ID (e.g., inventory, armor, offhand)
    pub container_id: i8,
}

impl MobEquipmentPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 31;

    /// Create a new MobEquipmentPacket
    pub fn new(runtime_entity_id: u64, item: ItemData) -> Self {
        Self {
            runtime_entity_id,
            item,
            ..Default::default()
        }
    }

    /// Set the inventory slot
    pub fn with_inventory_slot(mut self, slot: u8) -> Self {
        self.inventory_slot = slot;
        self
    }

    /// Set the hotbar slot
    pub fn with_hotbar_slot(mut self, slot: u8) -> Self {
        self.hotbar_slot = slot;
        self
    }

    /// Set the container ID
    pub fn with_container_id(mut self, id: i8) -> Self {
        self.container_id = id;
        self
    }
}

impl BedrockPacket for MobEquipmentPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::MobEquipment
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for MobEquipmentPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Runtime entity ID as unsigned VarLong
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // Item data (using v291 format as base)
        self.item.serialize_v291(buf);

        // Slots and container
        buf.put_u8(self.inventory_slot);
        buf.put_u8(self.hotbar_slot);
        buf.put_i8(self.container_id);

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let runtime_entity_id = buf.read_unsigned_var_long()?;
        let item = ItemData::deserialize_v291(buf)?;

        if buf.remaining() < 3 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let inventory_slot = buf.get_u8();
        let hotbar_slot = buf.get_u8();
        let container_id = buf.get_i8();

        Ok(Self {
            runtime_entity_id,
            item,
            inventory_slot,
            hotbar_slot,
            container_id,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty_item() {
        let packet = MobEquipmentPacket::new(12345, ItemData::air())
            .with_inventory_slot(10)
            .with_hotbar_slot(0)
            .with_container_id(0);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MobEquipmentPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.inventory_slot, 10);
        assert_eq!(decoded.hotbar_slot, 0);
        assert_eq!(decoded.container_id, 0);
    }

    #[test]
    fn test_roundtrip_with_item() {
        let item = ItemData::new(1, 64, 0); // Stone, stack of 64
        let packet = MobEquipmentPacket::new(999, item)
            .with_inventory_slot(36)
            .with_hotbar_slot(0)
            .with_container_id(0);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MobEquipmentPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 999);
        assert_eq!(decoded.item.runtime_id, 1);
        assert_eq!(decoded.item.count, 64);
        assert_eq!(decoded.inventory_slot, 36);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(MobEquipmentPacket::PACKET_ID, 31);
        assert_eq!(MobEquipmentPacket::packet_id(), 31);
    }
}
