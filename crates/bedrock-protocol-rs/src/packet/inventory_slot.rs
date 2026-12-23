//! Inventory slot packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/InventorySlotPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/InventorySlotPacket.java
//!
//! Serializers:
//! - v291: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/InventorySlotSerializer_v291.java
//! - v407: org/cloudburstmc/protocol/bedrock/codec/v407/serializer/InventorySlotSerializer_v407.java
//! - v712: org/cloudburstmc/protocol/bedrock/codec/v712/serializer/InventorySlotSerializer_v712.java
//! - v729: org/cloudburstmc/protocol/bedrock/codec/v729/serializer/InventorySlotSerializer_v729.java
//! - v748: org/cloudburstmc/protocol/bedrock/codec/v748/serializer/InventorySlotSerializer_v748.java
//! - v975: org/cloudburstmc/protocol/bedrock/codec/v975/serializer/InventorySlotSerializer_v975.java
//!
//! Packet ID: 50
//!
//! Tier 2 packet: Item serialization with version changes.
//! - v291: containerId + slot + item (writeItem)
//! - v407: containerId + slot + item (writeNetItem - adds netId)
//! - v712: adds dynamicId after slot
//! - v729: adds full containerNameData + dynamicContainerSize
//! - v748: replaces dynamicContainerSize with storageItem
//! - v975: storage item and item use NetworkItemStackDescriptor

use bytes::{Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::inventory_content::{ContainerSlotType, FullContainerName, ItemData};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 50
///
/// Sent to update a single slot in an inventory/container.
///
/// ## Version History
/// - v291: containerId + slot + item (writeItem format)
/// - v407: containerId + slot + item (writeNetItem format - adds netId)
/// - v712: adds dynamicId after slot
/// - v729: adds full containerNameData + dynamicContainerSize before item
/// - v748: replaces dynamicContainerSize with storageItem
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/InventorySlotPacket.java
#[derive(Debug, Clone, Default)]
pub struct InventorySlotPacket {
    /// Container/inventory ID
    pub container_id: u32,

    /// Slot index within the container
    pub slot: u32,

    /// The item in this slot
    pub item: ItemData,

    /// Container name data (v712+)
    /// v712: Just stores dynamicId
    /// v729+: Full containerNameData
    pub container_name_data: Option<FullContainerName>,

    /// Dynamic container size (v729-v747)
    /// Deprecated in v748 - use storage_item size instead
    pub dynamic_container_size: u32,

    /// Storage item (v748+)
    /// Used instead of dynamic_container_size
    pub storage_item: Option<ItemData>,
}

impl InventorySlotPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 50;

    /// Create a new InventorySlotPacket
    pub fn new(container_id: u32, slot: u32, item: ItemData) -> Self {
        Self {
            container_id,
            slot,
            item,
            container_name_data: Some(FullContainerName::default()),
            dynamic_container_size: 0,
            storage_item: Some(ItemData::air()),
        }
    }

    /// Create an empty slot packet (air)
    pub fn empty(container_id: u32, slot: u32) -> Self {
        Self::new(container_id, slot, ItemData::air())
    }
}

impl BedrockPacket for InventorySlotPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::InventorySlot
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for InventorySlotPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Container ID
        buf.write_unsigned_var_int(self.container_id);

        // Slot index
        buf.write_unsigned_var_int(self.slot);

        // v712-v728: Just dynamic ID (after slot, before item)
        if (712..729).contains(&version) {
            let dynamic_id = self.container_name_data
                .as_ref()
                .and_then(|c| c.dynamic_id)
                .unwrap_or(0);
            buf.write_unsigned_var_int(dynamic_id);
        }

        // v729+: Full container name data + dynamic size or storage item
        if version >= 729 {
            if version >= 975 {
                // v975 (InventorySlotSerializer_v975): containerNameData and storageItem both
                // became genuinely optional - `helper.writeOptionalNull(buffer, value, writer)`
                // writes a presence bool and, only if present, the value; unlike v729-974's
                // always-write-with-a-default behavior below, absence writes nothing further at
                // all. Writing a default value here instead of the presence bool desynced every
                // subsequent field on the wire.
                buf.write_bool(self.container_name_data.is_some());
                if let Some(ref container_name) = self.container_name_data {
                    container_name.serialize(buf);
                }
                buf.write_bool(self.storage_item.is_some());
                if let Some(ref storage) = self.storage_item {
                    storage.serialize_network_item_stack_descriptor(buf, version)?;
                }
            } else {
                if let Some(ref container_name) = self.container_name_data {
                    container_name.serialize(buf);
                } else {
                    // Default container name
                    FullContainerName::default().serialize(buf);
                }

                if version >= 748 {
                    // v748+: Storage item (before main item)
                    if let Some(ref storage) = self.storage_item {
                        storage.serialize_net_item(buf);
                    } else {
                        ItemData::air().serialize_net_item(buf);
                    }
                } else {
                    // v729-747: Dynamic container size
                    buf.write_unsigned_var_int(self.dynamic_container_size);
                }
            }
        }

        // Item (always last)
        if version >= 975 {
            self.item.serialize_network_item_stack_descriptor(buf, version)?;
        } else if version >= 431 {
            self.item.serialize_v431(buf);
        } else if version >= 407 {
            self.item.serialize_net_item_v407(buf);
        } else {
            self.item.serialize_v291(buf);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Container ID
        let container_id = buf.read_unsigned_var_int()?;

        // Slot index
        let slot = buf.read_unsigned_var_int()?;

        let mut container_name_data = None;
        let mut dynamic_container_size = 0;
        let mut storage_item = None;

        // v712-v728: Just dynamic ID
        if (712..729).contains(&version) {
            let dynamic_id = buf.read_unsigned_var_int()?;
            container_name_data = Some(FullContainerName {
                container: ContainerSlotType::Unknown,
                dynamic_id: if dynamic_id == 0 { None } else { Some(dynamic_id) },
            });
        }

        // v729+: Full container name data - see the matching comment in `serialize`.
        if version >= 729 {
            if version >= 975 {
                container_name_data = if buf.read_bool()? {
                    Some(FullContainerName::deserialize(buf)?)
                } else {
                    None
                };
                storage_item = if buf.read_bool()? {
                    Some(ItemData::deserialize_network_item_stack_descriptor(buf, version)?)
                } else {
                    None
                };
            } else {
                container_name_data = Some(FullContainerName::deserialize(buf)?);

                if version >= 748 {
                    // v748+: Storage item
                    storage_item = Some(ItemData::deserialize_net_item(buf)?);
                } else {
                    // v729-747: Dynamic container size
                    dynamic_container_size = buf.read_unsigned_var_int()?;
                }
            }
        }

        // Item (always last)
        let item = if version >= 975 {
            ItemData::deserialize_network_item_stack_descriptor(buf, version)?
        } else if version >= 431 {
            ItemData::deserialize_v431(buf)?
        } else if version >= 407 {
            ItemData::deserialize_net_item_v407(buf)?
        } else {
            ItemData::deserialize_v291(buf)?
        };

        Ok(Self {
            container_id,
            slot,
            item,
            container_name_data,
            dynamic_container_size,
            storage_item,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let packet = InventorySlotPacket::new(1, 5, ItemData::new(100, 64, 0));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventorySlotPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.container_id, 1);
        assert_eq!(decoded.slot, 5);
        assert_eq!(decoded.item.runtime_id, 100);
        assert_eq!(decoded.item.count, 64);
    }

    #[test]
    fn test_roundtrip_v407() {
        let mut item = ItemData::new(200, 32, 0);
        item.net_id = 999;
        let packet = InventorySlotPacket::new(2, 10, item);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventorySlotPacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.container_id, 2);
        assert_eq!(decoded.slot, 10);
        assert_eq!(decoded.item.runtime_id, 200);
        assert_eq!(decoded.item.net_id, 999);
    }

    #[test]
    fn test_roundtrip_v712() {
        let mut packet = InventorySlotPacket::new(3, 15, ItemData::new(50, 16, 0));
        packet.container_name_data = Some(FullContainerName {
            container: ContainerSlotType::Unknown,
            dynamic_id: Some(42),
        });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventorySlotPacket::deserialize(&mut read_buf, 712).unwrap();

        assert_eq!(decoded.container_id, 3);
        assert_eq!(decoded.slot, 15);
        let container_name = decoded.container_name_data.unwrap();
        assert_eq!(container_name.dynamic_id, Some(42));
    }

    #[test]
    fn test_roundtrip_v729() {
        let mut packet = InventorySlotPacket::new(5, 20, ItemData::new(100, 1, 0));
        packet.container_name_data = Some(FullContainerName::with_dynamic_id(
            ContainerSlotType::Inventory,
            123,
        ));
        packet.dynamic_container_size = 27;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 729).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventorySlotPacket::deserialize(&mut read_buf, 729).unwrap();

        assert_eq!(decoded.container_id, 5);
        assert_eq!(decoded.slot, 20);
        assert_eq!(decoded.dynamic_container_size, 27);
        let container_name = decoded.container_name_data.unwrap();
        assert_eq!(container_name.container, ContainerSlotType::Inventory);
        assert_eq!(container_name.dynamic_id, Some(123));
    }

    #[test]
    fn test_roundtrip_v748() {
        let mut packet = InventorySlotPacket::new(7, 0, ItemData::new(150, 5, 0));
        packet.container_name_data = Some(FullContainerName::new(ContainerSlotType::Hotbar));
        packet.storage_item = Some(ItemData::new(200, 10, 0));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 748).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventorySlotPacket::deserialize(&mut read_buf, 748).unwrap();

        assert_eq!(decoded.container_id, 7);
        assert_eq!(decoded.slot, 0);
        assert_eq!(decoded.item.runtime_id, 150);
        assert!(decoded.storage_item.is_some());
        let storage = decoded.storage_item.unwrap();
        assert_eq!(storage.runtime_id, 200);
    }

    #[test]
    fn test_v975_uses_network_item_descriptors_for_storage_and_slot() {
        let mut packet = InventorySlotPacket::new(7, 3, ItemData::new(0x123, 300, 0));
        packet.container_name_data = Some(FullContainerName::new(ContainerSlotType::Inventory));
        packet.storage_item = Some(ItemData::new(0x124, 1, 0));

        let mut v944 = BytesMut::new();
        packet.serialize(&mut v944, 944).unwrap();
        let mut v975 = BytesMut::new();
        packet.serialize(&mut v975, 975).unwrap();
        assert_ne!(v944, v975, "v975 replaces both legacy item encodings");

        let mut input = v975.freeze();
        let decoded = InventorySlotPacket::deserialize(&mut input, 975).unwrap();
        assert!(input.is_empty());
        assert_eq!(decoded.item.runtime_id, 0x123);
        assert_eq!(decoded.item.count, 300);
        assert_eq!(decoded.storage_item.unwrap().runtime_id, 0x124);
    }

    #[test]
    fn test_v975_absent_container_name_and_storage_item_write_only_a_presence_bool() {
        // Regression test: v975 (InventorySlotSerializer_v975) makes containerNameData and
        // storageItem genuinely optional via writeOptionalNull - absent means a single `false`
        // byte and NOTHING else, not a default-valued FullContainerName/NetworkItemStackDescriptor.
        // A real InventorySlot update for an untouched/air slot (the overwhelmingly common case
        // during normal play) previously wrote 8 extra unexpected bytes per field this way,
        // corrupting every InventorySlot packet a real client received for an air-item slot.
        let mut packet = InventorySlotPacket::new(124, 28, ItemData::air());
        packet.container_name_data = None;
        packet.storage_item = None;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();
        let bytes = buf.freeze();

        // WindowID(1) + Slot(1) + containerName presence bool=false(1) + storageItem presence
        // bool=false(1) + NewItem air descriptor (non-optional, always present) at v2168's
        // compact format(8, see serialize_network_item_stack_descriptor_v2168) = 12 bytes exactly.
        assert_eq!(
            bytes.len(),
            12,
            "expected exactly 12 bytes for WindowID+Slot+2 false presence bools+air NewItem \
             descriptor, got {} - absent optional fields are writing a default value instead of \
             just a presence bool",
            bytes.len()
        );

        let mut read_buf = bytes;
        let decoded = InventorySlotPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty(), "trailing bytes left after decode");
        assert!(decoded.container_name_data.is_none());
        assert!(decoded.storage_item.is_none());
        assert!(decoded.item.is_air());
    }

    #[test]
    fn test_empty_slot() {
        let packet = InventorySlotPacket::empty(0, 0);
        assert!(packet.item.is_air());

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = InventorySlotPacket::deserialize(&mut read_buf, 291).unwrap();
        assert!(decoded.item.is_air());
    }
}
