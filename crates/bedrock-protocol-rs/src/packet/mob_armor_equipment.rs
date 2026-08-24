//! Mob armor equipment packet
//!
//! Sends armor equipment information for an entity.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/MobArmorEquipmentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/MobArmorEquipmentPacket.java
//!
//! Serializers: v291, v712 (added body slot), v1001
//!
//! Packet ID: 32

use bytes::{Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::inventory_content::ItemData;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 32
///
/// Sends armor equipment information for an entity.
/// Used to sync what armor a mob or player is wearing.
///
/// ## Version History
/// - v291: Initial version (helmet, chestplate, leggings, boots)
/// - v712: Added body slot
/// - v1001: every item uses NetworkItemStackDescriptor
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/MobArmorEquipmentPacket.java
#[derive(Debug, Clone, Default)]
pub struct MobArmorEquipmentPacket {
    /// Runtime entity ID of the mob
    pub runtime_entity_id: u64,
    /// Helmet item
    pub helmet: ItemData,
    /// Chestplate item
    pub chestplate: ItemData,
    /// Leggings item
    pub leggings: ItemData,
    /// Boots item
    pub boots: ItemData,
    /// Body item (v712+, used for horse armor, wolf armor, etc.)
    pub body: ItemData,
}

impl MobArmorEquipmentPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 32;

    /// Create a new MobArmorEquipmentPacket with empty armor
    pub fn new(runtime_entity_id: u64) -> Self {
        Self {
            runtime_entity_id,
            ..Default::default()
        }
    }

    /// Set the helmet
    pub fn with_helmet(mut self, helmet: ItemData) -> Self {
        self.helmet = helmet;
        self
    }

    /// Set the chestplate
    pub fn with_chestplate(mut self, chestplate: ItemData) -> Self {
        self.chestplate = chestplate;
        self
    }

    /// Set the leggings
    pub fn with_leggings(mut self, leggings: ItemData) -> Self {
        self.leggings = leggings;
        self
    }

    /// Set the boots
    pub fn with_boots(mut self, boots: ItemData) -> Self {
        self.boots = boots;
        self
    }

    /// Set the body item (v712+)
    pub fn with_body(mut self, body: ItemData) -> Self {
        self.body = body;
        self
    }
}

impl BedrockPacket for MobArmorEquipmentPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::MobArmorEquipment
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for MobArmorEquipmentPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Runtime entity ID as unsigned VarLong
        buf.write_unsigned_var_long(self.runtime_entity_id);

        if version >= 1001 {
            self.helmet.serialize_network_item_stack_descriptor(buf, version)?;
            self.chestplate.serialize_network_item_stack_descriptor(buf, version)?;
            self.leggings.serialize_network_item_stack_descriptor(buf, version)?;
            self.boots.serialize_network_item_stack_descriptor(buf, version)?;
        } else {
            self.helmet.serialize_v291(buf);
            self.chestplate.serialize_v291(buf);
            self.leggings.serialize_v291(buf);
            self.boots.serialize_v291(buf);
        }

        // v712+: Body slot
        if version >= 1001 {
            self.body.serialize_network_item_stack_descriptor(buf, version)?;
        } else if version >= 712 {
            self.body.serialize_v291(buf);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        let helmet = if version >= 1001 {
            ItemData::deserialize_network_item_stack_descriptor(buf, version)?
        } else {
            ItemData::deserialize_v291(buf)?
        };
        let chestplate = if version >= 1001 {
            ItemData::deserialize_network_item_stack_descriptor(buf, version)?
        } else {
            ItemData::deserialize_v291(buf)?
        };
        let leggings = if version >= 1001 {
            ItemData::deserialize_network_item_stack_descriptor(buf, version)?
        } else {
            ItemData::deserialize_v291(buf)?
        };
        let boots = if version >= 1001 {
            ItemData::deserialize_network_item_stack_descriptor(buf, version)?
        } else {
            ItemData::deserialize_v291(buf)?
        };

        // v712+: Body slot
        let body = if version >= 1001 {
            ItemData::deserialize_network_item_stack_descriptor(buf, version)?
        } else if version >= 712 {
            ItemData::deserialize_v291(buf)?
        } else {
            ItemData::air()
        };

        Ok(Self {
            runtime_entity_id,
            helmet,
            chestplate,
            leggings,
            boots,
            body,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291_empty() {
        let packet = MobArmorEquipmentPacket::new(12345);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MobArmorEquipmentPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.helmet.runtime_id, 0);
        assert_eq!(decoded.chestplate.runtime_id, 0);
        assert_eq!(decoded.leggings.runtime_id, 0);
        assert_eq!(decoded.boots.runtime_id, 0);
    }

    #[test]
    fn test_roundtrip_v291_with_items() {
        let packet = MobArmorEquipmentPacket::new(999)
            .with_helmet(ItemData::new(310, 1, 0)) // Diamond helmet
            .with_chestplate(ItemData::new(311, 1, 0))
            .with_leggings(ItemData::new(312, 1, 0))
            .with_boots(ItemData::new(313, 1, 0));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MobArmorEquipmentPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 999);
        assert_eq!(decoded.helmet.runtime_id, 310);
        assert_eq!(decoded.chestplate.runtime_id, 311);
        assert_eq!(decoded.leggings.runtime_id, 312);
        assert_eq!(decoded.boots.runtime_id, 313);
    }

    #[test]
    fn test_roundtrip_v712_with_body() {
        let packet = MobArmorEquipmentPacket::new(777)
            .with_helmet(ItemData::new(310, 1, 0))
            .with_body(ItemData::new(417, 1, 0)); // Horse armor

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = MobArmorEquipmentPacket::deserialize(&mut read_buf, 712).unwrap();

        assert_eq!(decoded.runtime_entity_id, 777);
        assert_eq!(decoded.helmet.runtime_id, 310);
        assert_eq!(decoded.body.runtime_id, 417);
    }

    #[test]
    fn test_v1001_network_item_descriptor_boundary() {
        let packet = MobArmorEquipmentPacket::new(777)
            .with_helmet(ItemData::new(0x123, 300, 0))
            .with_chestplate(ItemData::new(0x124, 1, 0))
            .with_body(ItemData::new(0x125, 2, 0));

        let mut v975 = BytesMut::new();
        packet.serialize(&mut v975, 975).unwrap();
        let mut v1001 = BytesMut::new();
        packet.serialize(&mut v1001, 1001).unwrap();
        assert_ne!(v975, v1001, "v1001 switches all armor slots to descriptors");

        let mut input = v1001.freeze();
        let decoded = MobArmorEquipmentPacket::deserialize(&mut input, 1001).unwrap();
        assert!(input.is_empty());
        assert_eq!(decoded.helmet.runtime_id, 0x123);
        assert_eq!(decoded.helmet.count, 300);
        assert_eq!(decoded.chestplate.runtime_id, 0x124);
        assert_eq!(decoded.body.runtime_id, 0x125);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(MobArmorEquipmentPacket::PACKET_ID, 32);
        assert_eq!(MobArmorEquipmentPacket::packet_id(), 32);
    }
}
