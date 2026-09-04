//! Item registry packet.
//!
//! In protocol v2168, the current client names the item-definition payload
//! `ItemRegistry`; it is sent at packet ID 162 after `StartGame`.
//!
//! Ported from: org.cloudburstmc.protocol.bedrock.codec.v776.serializer.ItemComponentSerializer_v776
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v776/serializer/ItemComponentSerializer_v776.java

use bytes::{Buf, Bytes, BytesMut};
use std::any::Any;

use super::{BedrockPacket, BedrockPacketType, ItemDefinition, ItemVersion, VersionedPacket};
use crate::types::nbt::{read_network_nbt_compound_raw, write_network_nbt_compound_raw};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID 162: the v2168 item-definition registry sent after StartGame.
#[derive(Debug, Clone, Default)]
pub struct ItemRegistryPacket {
    /// Every vanilla and custom item definition available to the client.
    pub items: Vec<ItemDefinition>,
}

impl ItemRegistryPacket {
    pub const PACKET_ID: u32 = 162;

    pub fn with_items(items: Vec<ItemDefinition>) -> Self {
        Self { items }
    }
}

impl BedrockPacket for ItemRegistryPacket {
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

impl VersionedPacket for ItemRegistryPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.items.len() as u32);
        for item in &self.items {
            buf.write_string(&item.identifier);
            buf.extend_from_slice(&item.runtime_id.to_le_bytes());
            buf.write_bool(item.component_based);
            buf.write_var_int(item.version.ordinal());
            write_network_nbt_compound_raw(buf, &item.component_data);
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let count = buf.read_unsigned_var_int()? as usize;
        let mut items = Vec::with_capacity(count);
        for _ in 0..count {
            let identifier = buf.read_string()?;
            if buf.remaining() < 3 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let runtime_id = buf.get_i16_le();
            let component_based = buf.read_bool()?;
            let version = ItemVersion::from_ordinal(buf.read_var_int()?);
            let component_data = read_network_nbt_compound_raw(buf)?;
            items.push(ItemDefinition {
                identifier,
                runtime_id,
                version,
                component_based,
                component_data,
            });
        }
        Ok(Self { items })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::SyncEntityPropertyPacket;
    use crate::types::nbt::empty_network_compound;

    #[test]
    fn v2168_empty_registry_has_current_packet_id_and_varint_count() {
        let packet = ItemRegistryPacket::default();
        let mut encoded = BytesMut::new();
        packet.serialize(&mut encoded, 2168).unwrap();
        assert_eq!(ItemRegistryPacket::packet_id(), 162);
        assert_ne!(
            ItemRegistryPacket::packet_id(),
            SyncEntityPropertyPacket::packet_id(),
            "ItemRegistry must not collide with SyncEntityProperty (ID 165)"
        );
        assert_eq!(encoded.as_ref(), &[0]);

        let mut encoded = encoded.freeze();
        let decoded = ItemRegistryPacket::deserialize(&mut encoded, 2168).unwrap();
        assert!(decoded.items.is_empty());
    }

    #[test]
    fn v2168_registry_preserves_the_item_definition_wire_shape() {
        let packet = ItemRegistryPacket::with_items(vec![ItemDefinition {
            identifier: "minecraft:shield".to_owned(),
            runtime_id: 355,
            version: ItemVersion::Legacy,
            component_based: false,
            component_data: Vec::new(),
        }]);
        let mut encoded = BytesMut::new();
        packet.serialize(&mut encoded, 2168).unwrap();
        let mut expected = vec![1, 16]; // One item and the 16-byte identifier length.
        expected.extend_from_slice(b"minecraft:shield");
        // Network NBT encodes an empty compound as TAG_Compound, VarInt(0)
        // for its root name, then TAG_End. It is deliberately three bytes,
        // unlike the four-byte little-endian NBT representation.
        expected.extend_from_slice(&[0x63, 0x01, 0, 0, 10, 0, 0]);
        assert_eq!(encoded.as_ref(), expected.as_slice());

        let mut encoded = encoded.freeze();
        let decoded = ItemRegistryPacket::deserialize(&mut encoded, 2168).unwrap();
        assert_eq!(decoded.items.len(), 1);
        assert_eq!(decoded.items[0].identifier, "minecraft:shield");
        assert_eq!(decoded.items[0].runtime_id, 355);
        assert_eq!(decoded.items[0].version, ItemVersion::Legacy);
        assert!(!decoded.items[0].component_based);
        assert_eq!(decoded.items[0].component_data, empty_network_compound());
        assert_eq!(encoded.remaining(), 0, "the NBT field must end on its TAG_End");

        let mut reencoded = BytesMut::new();
        decoded.serialize(&mut reencoded, 2168).unwrap();
        assert_eq!(reencoded.as_ref(), expected.as_slice());
    }
}
