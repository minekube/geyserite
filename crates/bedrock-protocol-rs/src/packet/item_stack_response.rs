//! Item stack response packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ItemStackResponsePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ItemStackResponsePacket.java
//!
//! Serializers: v407, v419 (+ helper changes in v422, v428, v712, v766)
//!
//! Packet ID: 148
//!
//! Tier 2 packet: Complex version evolution in item entry format.
//!
//! Version History:
//! - v407: Initial with success boolean, basic slot info
//! - v419: success -> result enum (byte)
//! - v422: Adds customName to slot entries
//! - v428: Adds durabilityCorrection to slot entries
//! - v712: Container uses FullContainerName instead of just ContainerSlotType
//! - v766: Adds filteredCustomName (before durabilityCorrection)

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::packet::inventory_content::{ContainerSlotType, FullContainerName};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Status of an item stack response
///
/// Ported from: ItemStackResponseStatus.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ItemStackResponseStatus {
    /// The transaction request was valid
    #[default]
    Ok = 0,
    /// The transaction request was invalid
    Error = 1,
}

impl ItemStackResponseStatus {
    pub fn from_ordinal(value: u8) -> Self {
        match value {
            0 => Self::Ok,
            1 => Self::Error,
            _ => Self::Error,
        }
    }

    pub fn ordinal(&self) -> u8 {
        *self as u8
    }
}

/// Slot info in an item stack response
///
/// Ported from: ItemStackResponseSlot.java
#[derive(Debug, Clone, Default)]
pub struct ItemStackResponseSlot {
    /// Slot index
    pub slot: u8,
    /// Hotbar slot index
    pub hotbar_slot: u8,
    /// Item count
    pub count: u8,
    /// Network stack ID of the new stack
    pub stack_network_id: i32,
    /// Custom name of renamed item (v422+)
    pub custom_name: String,
    /// Durability correction (v428+)
    pub durability_correction: i32,
    /// Filtered custom name (v766+)
    pub filtered_custom_name: String,
}

impl ItemStackResponseSlot {
    pub fn new(slot: u8, hotbar_slot: u8, count: u8, stack_network_id: i32) -> Self {
        Self {
            slot,
            hotbar_slot,
            count,
            stack_network_id,
            ..Default::default()
        }
    }
}

/// Container info in an item stack response
///
/// Ported from: ItemStackResponseContainer.java
#[derive(Debug, Clone, Default)]
pub struct ItemStackResponseContainer {
    /// Container type (deprecated in v712)
    pub container: ContainerSlotType,
    /// Full container name (v712+)
    pub container_name: Option<FullContainerName>,
    /// Slot items in this container
    pub items: Vec<ItemStackResponseSlot>,
}

impl ItemStackResponseContainer {
    pub fn new(container: ContainerSlotType, items: Vec<ItemStackResponseSlot>) -> Self {
        Self {
            container,
            container_name: None,
            items,
        }
    }

    pub fn with_full_name(container_name: FullContainerName, items: Vec<ItemStackResponseSlot>) -> Self {
        Self {
            container: container_name.container,
            container_name: Some(container_name),
            items,
        }
    }
}

/// Individual response to an ItemStackRequest
///
/// Ported from: ItemStackResponse.java
#[derive(Debug, Clone, Default)]
pub struct ItemStackResponse {
    /// Response status (v419+, replaces success bool)
    pub result: ItemStackResponseStatus,
    /// Request ID this is responding to
    pub request_id: i32,
    /// Containers that changed
    pub containers: Vec<ItemStackResponseContainer>,
}

impl ItemStackResponse {
    pub fn success(request_id: i32, containers: Vec<ItemStackResponseContainer>) -> Self {
        Self {
            result: ItemStackResponseStatus::Ok,
            request_id,
            containers,
        }
    }

    pub fn error(request_id: i32) -> Self {
        Self {
            result: ItemStackResponseStatus::Error,
            request_id,
            containers: Vec::new(),
        }
    }
}

/// Packet ID: 148
///
/// Sent by the server in response to ItemStackRequest packets.
/// Used to approve or reject inventory transaction requests.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ItemStackResponsePacket.java
#[derive(Debug, Clone, Default)]
pub struct ItemStackResponsePacket {
    /// Response entries
    pub entries: Vec<ItemStackResponse>,
}

impl ItemStackResponsePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 148;

    /// Create a new empty ItemStackResponsePacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with responses
    pub fn with_entries(entries: Vec<ItemStackResponse>) -> Self {
        Self { entries }
    }
}

impl BedrockPacket for ItemStackResponsePacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // ItemStackResponse not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for ItemStackResponsePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Write entries count
        buf.write_unsigned_var_int(self.entries.len() as u32);

        for response in &self.entries {
            Self::write_response(buf, response, version)?;
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let count = buf.read_unsigned_var_int()? as usize;
        let mut entries = Vec::with_capacity(count);

        for _ in 0..count {
            entries.push(Self::read_response(buf, version)?);
        }

        Ok(Self { entries })
    }
}

impl ItemStackResponsePacket {
    fn write_response(buf: &mut BytesMut, response: &ItemStackResponse, version: i32) -> Result<(), ProtocolError> {
        // Status: bool in v407, byte in v419+
        if version >= 419 {
            buf.put_u8(response.result.ordinal());
        } else {
            buf.write_bool(response.result == ItemStackResponseStatus::Ok);
        }

        buf.write_var_int(response.request_id);

        if version >= 2168 {
            // v2168 drops the `result != OK` gate entirely: container presence is now driven
            // purely by whether there are any containers, regardless of status, behind two
            // bool-prefixed optionals (the first is a constant `true`, matching CloudburstMC's
            // own serializer exactly).
            buf.write_bool(true);
            if response.containers.is_empty() {
                buf.write_bool(false);
                return Ok(());
            }
            buf.write_bool(true);
            buf.write_unsigned_var_int(response.containers.len() as u32);
            for container in &response.containers {
                Self::write_container(buf, container, version)?;
            }
            return Ok(());
        }

        // Only write containers if successful
        if response.result != ItemStackResponseStatus::Ok {
            return Ok(());
        }

        // Write containers
        buf.write_unsigned_var_int(response.containers.len() as u32);
        for container in &response.containers {
            Self::write_container(buf, container, version)?;
        }

        Ok(())
    }

    fn read_response(buf: &mut Bytes, version: i32) -> Result<ItemStackResponse, ProtocolError> {
        let result = if version >= 419 {
            ItemStackResponseStatus::from_ordinal(buf.get_u8())
        } else if buf.read_bool()? {
            ItemStackResponseStatus::Ok
        } else {
            ItemStackResponseStatus::Error
        };

        let request_id = buf.read_var_int()?;

        if version >= 2168 {
            let containers = if buf.read_bool()? && buf.read_bool()? {
                let container_count = buf.read_unsigned_var_int()? as usize;
                let mut containers = Vec::with_capacity(container_count.min(4096));
                for _ in 0..container_count {
                    containers.push(Self::read_container(buf, version)?);
                }
                containers
            } else {
                Vec::new()
            };
            return Ok(ItemStackResponse {
                result,
                request_id,
                containers,
            });
        }

        if result != ItemStackResponseStatus::Ok {
            return Ok(ItemStackResponse {
                result,
                request_id,
                containers: Vec::new(),
            });
        }

        // Read containers
        let container_count = buf.read_unsigned_var_int()? as usize;
        let mut containers = Vec::with_capacity(container_count);

        for _ in 0..container_count {
            containers.push(Self::read_container(buf, version)?);
        }

        Ok(ItemStackResponse {
            result,
            request_id,
            containers,
        })
    }

    fn write_container(buf: &mut BytesMut, container: &ItemStackResponseContainer, version: i32) -> Result<(), ProtocolError> {
        // Container type: FullContainerName in v712+, ContainerSlotType before
        if version >= 712 {
            if let Some(ref name) = container.container_name {
                name.serialize(buf);
            } else {
                FullContainerName::new(container.container).serialize(buf);
            }
        } else {
            buf.put_u8(container.container.legacy_id(version));
        }

        // Items
        buf.write_unsigned_var_int(container.items.len() as u32);
        for item in &container.items {
            Self::write_slot(buf, item, version)?;
        }

        Ok(())
    }

    fn read_container(buf: &mut Bytes, version: i32) -> Result<ItemStackResponseContainer, ProtocolError> {
        let (container, container_name) = if version >= 712 {
            let name = FullContainerName::deserialize(buf)?;
            (name.container, Some(name))
        } else {
            let slot_type = ContainerSlotType::from_legacy_id(buf.get_u8(), version).unwrap_or(ContainerSlotType::Unknown);
            (slot_type, None)
        };

        let item_count = buf.read_unsigned_var_int()? as usize;
        let mut items = Vec::with_capacity(item_count);

        for _ in 0..item_count {
            items.push(Self::read_slot(buf, version)?);
        }

        Ok(ItemStackResponseContainer {
            container,
            container_name,
            items,
        })
    }

    fn write_slot(buf: &mut BytesMut, slot: &ItemStackResponseSlot, version: i32) -> Result<(), ProtocolError> {
        buf.put_u8(slot.slot);
        buf.put_u8(slot.hotbar_slot);
        buf.put_u8(slot.count);
        if version >= 2168 {
            // Ported from: `BedrockCodecHelper_v2168.writeItemEntry`
            buf.write_bool(true);
            buf.write_bool(slot.stack_network_id > 0);
        }
        if version < 2168 || slot.stack_network_id > 0 {
            buf.write_var_int(slot.stack_network_id);
        }

        // v422+: custom name
        if version >= 422 {
            buf.write_string(&slot.custom_name);
        }

        // v766+: filtered custom name (before durability in v766)
        if version >= 766 {
            if version >= 2168 {
                buf.write_bool(true);
            }
            buf.write_string(&slot.filtered_custom_name);
        }

        // v428+: durability correction
        if version >= 428 {
            buf.write_var_int(slot.durability_correction);
        }

        Ok(())
    }

    fn read_slot(buf: &mut Bytes, version: i32) -> Result<ItemStackResponseSlot, ProtocolError> {
        let slot = buf.get_u8();
        let hotbar_slot = buf.get_u8();
        let count = buf.get_u8();
        let has_network_id = version < 2168 || (buf.read_bool()? && buf.read_bool()?);
        let stack_network_id = if has_network_id { buf.read_var_int()? } else { 0 };

        let custom_name = if version >= 422 {
            buf.read_string()?
        } else {
            String::new()
        };

        let filtered_custom_name = if version >= 766 && (version < 2168 || buf.read_bool()?) {
            buf.read_string()?
        } else {
            String::new()
        };

        let durability_correction = if version >= 428 {
            buf.read_var_int()?
        } else {
            0
        };

        Ok(ItemStackResponseSlot {
            slot,
            hotbar_slot,
            count,
            stack_network_id,
            custom_name,
            durability_correction,
            filtered_custom_name,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_status_enum() {
        assert_eq!(ItemStackResponseStatus::from_ordinal(0), ItemStackResponseStatus::Ok);
        assert_eq!(ItemStackResponseStatus::from_ordinal(1), ItemStackResponseStatus::Error);
        assert_eq!(ItemStackResponseStatus::Ok.ordinal(), 0);
    }

    #[test]
    fn test_roundtrip_v407_success() {
        let packet = ItemStackResponsePacket::with_entries(vec![
            ItemStackResponse::success(
                123,
                vec![ItemStackResponseContainer::new(
                    ContainerSlotType::Inventory,
                    vec![ItemStackResponseSlot::new(0, 0, 64, 1001)],
                )],
            ),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackResponsePacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.entries.len(), 1);
        assert_eq!(decoded.entries[0].result, ItemStackResponseStatus::Ok);
        assert_eq!(decoded.entries[0].request_id, 123);
        assert_eq!(decoded.entries[0].containers.len(), 1);
    }

    #[test]
    fn test_roundtrip_v407_error() {
        let packet = ItemStackResponsePacket::with_entries(vec![
            ItemStackResponse::error(456),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackResponsePacket::deserialize(&mut read_buf, 407).unwrap();

        assert_eq!(decoded.entries.len(), 1);
        assert_eq!(decoded.entries[0].result, ItemStackResponseStatus::Error);
        assert_eq!(decoded.entries[0].request_id, 456);
        assert!(decoded.entries[0].containers.is_empty());
    }

    #[test]
    fn test_roundtrip_v419() {
        let packet = ItemStackResponsePacket::with_entries(vec![
            ItemStackResponse::success(789, vec![]),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackResponsePacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.entries[0].result, ItemStackResponseStatus::Ok);
    }

    #[test]
    fn test_roundtrip_v2168_error_with_containers() {
        // v2168 drops the `result != OK` gate: container presence is now driven purely by
        // whether containers are non-empty, regardless of status.
        let packet = ItemStackResponsePacket::with_entries(vec![
            ItemStackResponse {
                result: ItemStackResponseStatus::Error,
                request_id: 42,
                containers: vec![ItemStackResponseContainer::new(
                    ContainerSlotType::Inventory,
                    vec![ItemStackResponseSlot::new(0, 0, 64, 1001)],
                )],
            },
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackResponsePacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.entries[0].result, ItemStackResponseStatus::Error);
        assert_eq!(decoded.entries[0].containers.len(), 1);
    }

    #[test]
    fn slots_have_optional_values_since_v2168() {
        let mut slot = ItemStackResponseSlot::new(3, 3, 10, 7);
        slot.durability_correction = 1;
        for (slot, expected) in [
            (slot, vec![3, 3, 10, 1, 1, 14, 0, 1, 0, 2]),
            (ItemStackResponseSlot::new(4, 4, 0, 0), vec![4, 4, 0, 1, 0, 0, 1, 0, 0]),
        ] {
            let mut buf = BytesMut::new();
            ItemStackResponsePacket::write_slot(&mut buf, &slot, 2168).unwrap();
            assert_eq!(buf.to_vec(), expected);
            let mut buf = buf.freeze();
            let read = ItemStackResponsePacket::read_slot(&mut buf, 2168).unwrap();
            assert!(buf.is_empty());
            assert_eq!(read.stack_network_id, slot.stack_network_id);
            assert_eq!(read.durability_correction, slot.durability_correction);
        }
    }

    #[test]
    fn test_roundtrip_v2168_success_no_containers() {
        let packet = ItemStackResponsePacket::with_entries(vec![
            ItemStackResponse::success(789, vec![]),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackResponsePacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.entries[0].result, ItemStackResponseStatus::Ok);
        assert!(decoded.entries[0].containers.is_empty());
    }

    #[test]
    fn test_roundtrip_v422_with_custom_name() {
        let packet = ItemStackResponsePacket::with_entries(vec![
            ItemStackResponse::success(
                1,
                vec![ItemStackResponseContainer::new(
                    ContainerSlotType::Hotbar,
                    vec![ItemStackResponseSlot {
                        slot: 0,
                        hotbar_slot: 0,
                        count: 1,
                        stack_network_id: 100,
                        custom_name: "My Sword".to_string(),
                        durability_correction: 0,
                        filtered_custom_name: String::new(),
                    }],
                )],
            ),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 422).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackResponsePacket::deserialize(&mut read_buf, 422).unwrap();

        assert_eq!(decoded.entries[0].containers[0].items[0].custom_name, "My Sword");
    }

    #[test]
    fn test_roundtrip_v428_with_durability() {
        let packet = ItemStackResponsePacket::with_entries(vec![
            ItemStackResponse::success(
                2,
                vec![ItemStackResponseContainer::new(
                    ContainerSlotType::Armor,
                    vec![ItemStackResponseSlot {
                        slot: 0,
                        hotbar_slot: 0,
                        count: 1,
                        stack_network_id: 200,
                        custom_name: String::new(),
                        durability_correction: 50,
                        filtered_custom_name: String::new(),
                    }],
                )],
            ),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 428).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackResponsePacket::deserialize(&mut read_buf, 428).unwrap();

        assert_eq!(decoded.entries[0].containers[0].items[0].durability_correction, 50);
    }

    #[test]
    fn test_roundtrip_v712_with_full_container_name() {
        let packet = ItemStackResponsePacket::with_entries(vec![
            ItemStackResponse::success(
                3,
                vec![ItemStackResponseContainer::with_full_name(
                    FullContainerName::with_dynamic_id(ContainerSlotType::Inventory, 42),
                    vec![ItemStackResponseSlot::new(5, 5, 32, 300)],
                )],
            ),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackResponsePacket::deserialize(&mut read_buf, 712).unwrap();

        let container_name = decoded.entries[0].containers[0].container_name.as_ref().unwrap();
        assert_eq!(container_name.dynamic_id, Some(42));
    }

    #[test]
    fn test_roundtrip_v766_with_filtered_name() {
        let packet = ItemStackResponsePacket::with_entries(vec![
            ItemStackResponse::success(
                4,
                vec![ItemStackResponseContainer::new(
                    ContainerSlotType::Offhand,
                    vec![ItemStackResponseSlot {
                        slot: 0,
                        hotbar_slot: 0,
                        count: 1,
                        stack_network_id: 400,
                        custom_name: "Bad Word".to_string(),
                        durability_correction: 0,
                        filtered_custom_name: "*** Word".to_string(),
                    }],
                )],
            ),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 766).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackResponsePacket::deserialize(&mut read_buf, 766).unwrap();

        assert_eq!(decoded.entries[0].containers[0].items[0].filtered_custom_name, "*** Word");
    }

    #[test]
    fn test_empty_packet() {
        let packet = ItemStackResponsePacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemStackResponsePacket::deserialize(&mut read_buf, 419).unwrap();

        assert!(decoded.entries.is_empty());
    }
}
