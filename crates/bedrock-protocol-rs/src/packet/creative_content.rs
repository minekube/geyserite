//! Creative content packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/CreativeContentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/CreativeContentPacket.java
//!
//! Serializers:
//! - v407: contents array only (netId + itemInstance)
//! - v776+: groups array + contents array (with groupId per item)
//!
//! Link v407: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v407/serializer/CreativeContentSerializer_v407.java
//! Link v776: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v776/serializer/CreativeContentSerializer_v776.java
//!
//! **Item wire format:** `writeCreativeGroup`/`writeCreativeItem` write embedded items via
//! `BedrockCodecHelper#writeItemInstance`, NOT `writeItem`/`writeNetItem`
//! (`ItemData::serialize_v291`/`serialize_v431` in this crate). See
//! [`crate::packet::inventory_content::ItemData::serialize_item_instance`] for that format and
//! its own version boundaries (v291/v431/v2168), which are independent of this packet's own
//! v407/v776 boundaries.
//!
//! **Known gap:** `CreativeContentSerializer_v2168` also restructures the *packet envelope*
//! itself (category becomes a 1-byte ordinal instead of a 4-byte LE int, and count-prefixing
//! moves to `writeArray`/`readArray` semantics) - unrelated to the item wire format fixed here.
//! Not implemented: `network::protocol::SUPPORTED_PROTOCOLS` in geyserite-core currently caps out
//! at v924, well below v2168, so this packet's own `serialize`/`deserialize` below only implement
//! the v407/v776 envelope boundaries.
//! Link v2168: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/codec/v2168/serializer/CreativeContentSerializer_v2168.java
//!
//! Packet ID: 145 (since v407)
//!
//! Tier 2 packet: Version-dependent format with item instance serialization.
//!
//! Sent by the server to set the creative inventory's content for a player.
//! Introduced in 1.16, this packet replaces the previous method of sending
//! InventoryContent packets with creative inventory window ID.

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::inventory_content::ItemData;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Creative item category for grouping items in the creative menu
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/CreativeItemCategory.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum CreativeItemCategory {
    /// All items (default tab)
    #[default]
    All = 0,
    /// Construction blocks (building materials)
    Construction = 1,
    /// Nature items (plants, natural blocks)
    Nature = 2,
    /// Equipment (tools, weapons, armor)
    Equipment = 3,
    /// Items (misc items)
    Items = 4,
    /// Command-only items (not shown in normal creative)
    ItemCommandOnly = 5,
    /// Undefined category
    Undefined = 6,
}

impl CreativeItemCategory {
    pub fn from_id(id: i32) -> Self {
        match id {
            0 => Self::All,
            1 => Self::Construction,
            2 => Self::Nature,
            3 => Self::Equipment,
            4 => Self::Items,
            5 => Self::ItemCommandOnly,
            6 => Self::Undefined,
            _ => Self::Undefined,
        }
    }

    pub fn id(&self) -> i32 {
        *self as i32
    }
}

/// Creative item group (category header in creative menu)
///
/// Introduced in v776 for better organization of the creative inventory.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/CreativeItemGroup.java
#[derive(Debug, Clone, Default)]
pub struct CreativeItemGroup {
    /// Category this group belongs to
    pub category: CreativeItemCategory,
    /// Display name of the group
    pub name: String,
    /// Icon item for the group
    pub icon: ItemData,
}

impl CreativeItemGroup {
    /// Create a new creative item group
    pub fn new(category: CreativeItemCategory, name: impl Into<String>, icon: ItemData) -> Self {
        Self {
            category,
            name: name.into(),
            icon,
        }
    }

    /// Serialize the group (v776+ format).
    ///
    /// The icon is written via `writeItemInstance` (see [`ItemData::serialize_item_instance`]),
    /// NOT `writeItem`/`serialize_v291` - `CreativeGroupSerializer`/`writeCreativeGroup` in
    /// CloudburstMC/Protocol call `helper.writeItemInstance(buffer, group.getIcon())`, a
    /// different wire format (no hasNetId/netId, and its own v431/v2168 boundaries).
    ///
    /// Ported from: org/cloudburstmc/protocol/bedrock/codec/v776/serializer/CreativeContentSerializer_v776.java#writeCreativeGroup
    pub fn serialize(&self, buf: &mut BytesMut, version: i32) {
        // Category encoding changed from a 4-byte LE int to a single byte at v2168.
        if version >= 2168 {
            buf.put_u8(self.category.id() as u8);
        } else {
            buf.put_i32_le(self.category.id());
        }
        buf.write_string(&self.name);
        self.icon.serialize_item_instance(buf, version);
    }

    /// Deserialize the group (v776+ format). See [`Self::serialize`].
    pub fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let category = if version >= 2168 {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            CreativeItemCategory::from_id(buf.get_u8() as i32)
        } else {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            CreativeItemCategory::from_id(buf.get_i32_le())
        };
        let name = buf.read_string()?;
        let icon = ItemData::deserialize_item_instance(buf, version)?;
        Ok(Self {
            category,
            name,
            icon,
        })
    }
}

/// Creative item data entry
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/CreativeItemData.java
#[derive(Debug, Clone, Default)]
pub struct CreativeItemData {
    /// The item data
    pub item: ItemData,
    /// Network ID for this creative item entry
    pub net_id: u32,
    /// Group ID this item belongs to (v776+, 0 = no group)
    pub group_id: u32,
}

impl CreativeItemData {
    /// Create a new creative item entry
    pub fn new(item: ItemData, net_id: u32) -> Self {
        Self {
            item,
            net_id,
            group_id: 0,
        }
    }

    /// Create with group ID (v776+)
    pub fn with_group(item: ItemData, net_id: u32, group_id: u32) -> Self {
        Self {
            item,
            net_id,
            group_id,
        }
    }

    /// Serialize (v407 format).
    ///
    /// The item is written via `writeItemInstance` (see [`ItemData::serialize_item_instance`]),
    /// NOT `writeItem`/`serialize_v291` - `writeCreativeItem` in CloudburstMC/Protocol calls
    /// `helper.writeItemInstance(buffer, item.getItem())`.
    ///
    /// Ported from: org/cloudburstmc/protocol/bedrock/codec/v407/serializer/CreativeContentSerializer_v407.java#writeCreativeItem
    pub fn serialize_v407(&self, buf: &mut BytesMut, version: i32) {
        buf.write_unsigned_var_int(self.net_id);
        self.item.serialize_item_instance(buf, version);
    }

    /// Deserialize (v407 format). See [`Self::serialize_v407`].
    pub fn deserialize_v407(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let net_id = buf.read_unsigned_var_int()?;
        let item = ItemData::deserialize_item_instance(buf, version)?;
        Ok(Self {
            item,
            net_id,
            group_id: 0,
        })
    }

    /// Serialize (v776+ format - includes group_id). See [`Self::serialize_v407`] for the item
    /// instance format note.
    pub fn serialize_v776(&self, buf: &mut BytesMut, version: i32) {
        buf.write_unsigned_var_int(self.net_id);
        self.item.serialize_item_instance(buf, version);
        buf.write_unsigned_var_int(self.group_id);
    }

    /// Deserialize (v776+ format - includes group_id)
    pub fn deserialize_v776(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let net_id = buf.read_unsigned_var_int()?;
        let item = ItemData::deserialize_item_instance(buf, version)?;
        let group_id = buf.read_unsigned_var_int()?;
        Ok(Self {
            item,
            net_id,
            group_id,
        })
    }
}

/// Packet ID: 145
///
/// Sets the creative inventory's content for a player.
///
/// ## Version History
/// - v407: Just contents array (netId + itemInstance for each)
/// - v776+: Groups array (categories) + contents array (with groupId per item)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/CreativeContentPacket.java
#[derive(Debug, Clone, Default)]
pub struct CreativeContentPacket {
    /// Creative item groups/categories (v776+)
    pub groups: Vec<CreativeItemGroup>,
    /// Creative item contents
    pub contents: Vec<CreativeItemData>,
    /// Raw pre-serialized data (for passing through captured packets)
    /// When set, this is serialized directly instead of groups/contents
    raw_data: Option<Vec<u8>>,
}

impl CreativeContentPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 145;

    /// Create a new empty CreativeContentPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with contents (v407 style)
    pub fn with_contents(contents: Vec<CreativeItemData>) -> Self {
        Self {
            groups: Vec::new(),
            contents,
            raw_data: None,
        }
    }

    /// Create with groups and contents (v776+ style)
    pub fn with_groups(groups: Vec<CreativeItemGroup>, contents: Vec<CreativeItemData>) -> Self {
        Self { groups, contents, raw_data: None }
    }

    /// Create from pre-serialized raw packet body data.
    ///
    /// This is useful for passing through captured packet data without
    /// having to deserialize and re-serialize complex item data.
    pub fn from_raw_data(data: Vec<u8>) -> Self {
        Self {
            groups: Vec::new(),
            contents: Vec::new(),
            raw_data: Some(data),
        }
    }
}

impl BedrockPacket for CreativeContentPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // CREATIVE_CONTENT not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for CreativeContentPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // If we have raw pre-serialized data, use it directly
        if let Some(ref data) = self.raw_data {
            buf.extend_from_slice(data);
            return Ok(());
        }

        if version >= 776 {
            // Write groups array
            buf.write_unsigned_var_int(self.groups.len() as u32);
            for group in &self.groups {
                group.serialize(buf, version);
            }

            // Write contents with group ID
            buf.write_unsigned_var_int(self.contents.len() as u32);
            for item in &self.contents {
                item.serialize_v776(buf, version);
            }
        } else {
            // v407 format - just contents
            buf.write_unsigned_var_int(self.contents.len() as u32);
            for item in &self.contents {
                item.serialize_v407(buf, version);
            }
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let (groups, contents) = if version >= 776 {
            // Read groups array
            let groups_count = buf.read_unsigned_var_int()? as usize;
            let mut groups = Vec::with_capacity(groups_count);
            for _ in 0..groups_count {
                groups.push(CreativeItemGroup::deserialize(buf, version)?);
            }

            // Read contents with group ID
            let contents_count = buf.read_unsigned_var_int()? as usize;
            let mut contents = Vec::with_capacity(contents_count);
            for _ in 0..contents_count {
                contents.push(CreativeItemData::deserialize_v776(buf, version)?);
            }

            (groups, contents)
        } else {
            // v407 format - just contents
            let count = buf.read_unsigned_var_int()? as usize;
            let mut contents = Vec::with_capacity(count);
            for _ in 0..count {
                contents.push(CreativeItemData::deserialize_v407(buf, version)?);
            }

            (Vec::new(), contents)
        };

        Ok(Self { groups, contents, raw_data: None })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_creative_item_category() {
        assert_eq!(CreativeItemCategory::Construction.id(), 1);
        assert_eq!(
            CreativeItemCategory::from_id(1),
            CreativeItemCategory::Construction
        );
        assert_eq!(
            CreativeItemCategory::from_id(99),
            CreativeItemCategory::Undefined
        );
    }

    #[test]
    fn test_roundtrip_v407_empty() {
        let packet = CreativeContentPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CreativeContentPacket::deserialize(&mut read_buf, 407).unwrap();

        assert!(decoded.groups.is_empty());
        assert!(decoded.contents.is_empty());
    }

    #[test]
    fn test_roundtrip_v407_with_items() {
        let contents = vec![
            CreativeItemData::new(ItemData::new(100, 64, 0), 1),
            CreativeItemData::new(ItemData::new(200, 1, 5), 2),
            CreativeItemData::new(ItemData::air(), 3),
        ];
        let packet = CreativeContentPacket::with_contents(contents);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CreativeContentPacket::deserialize(&mut read_buf, 407).unwrap();

        assert!(decoded.groups.is_empty());
        assert_eq!(decoded.contents.len(), 3);
        assert_eq!(decoded.contents[0].net_id, 1);
        assert_eq!(decoded.contents[0].item.runtime_id, 100);
        assert_eq!(decoded.contents[1].net_id, 2);
        assert_eq!(decoded.contents[1].item.damage, 5);
        assert!(decoded.contents[2].item.is_air());
    }

    #[test]
    fn test_roundtrip_v776_empty() {
        let packet = CreativeContentPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 776).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CreativeContentPacket::deserialize(&mut read_buf, 776).unwrap();

        assert!(decoded.groups.is_empty());
        assert!(decoded.contents.is_empty());
    }

    #[test]
    fn test_roundtrip_v776_with_groups() {
        let groups = vec![
            CreativeItemGroup::new(
                CreativeItemCategory::Construction,
                "Building Blocks",
                ItemData::new(1, 1, 0),
            ),
            CreativeItemGroup::new(
                CreativeItemCategory::Nature,
                "Nature",
                ItemData::new(2, 1, 0),
            ),
        ];
        let contents = vec![
            CreativeItemData::with_group(ItemData::new(100, 64, 0), 1, 1), // in group 1
            CreativeItemData::with_group(ItemData::new(200, 32, 0), 2, 2), // in group 2
            CreativeItemData::with_group(ItemData::new(300, 16, 0), 3, 0), // no group
        ];
        let packet = CreativeContentPacket::with_groups(groups, contents);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 776).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CreativeContentPacket::deserialize(&mut read_buf, 776).unwrap();

        // Check groups
        assert_eq!(decoded.groups.len(), 2);
        assert_eq!(decoded.groups[0].category, CreativeItemCategory::Construction);
        assert_eq!(decoded.groups[0].name, "Building Blocks");
        assert_eq!(decoded.groups[1].category, CreativeItemCategory::Nature);

        // Check contents
        assert_eq!(decoded.contents.len(), 3);
        assert_eq!(decoded.contents[0].group_id, 1);
        assert_eq!(decoded.contents[1].group_id, 2);
        assert_eq!(decoded.contents[2].group_id, 0);
    }

    #[test]
    fn test_roundtrip_v2168_category_is_single_byte() {
        let groups = vec![CreativeItemGroup::new(
            CreativeItemCategory::Nature,
            "Nature",
            ItemData::new(2, 1, 0),
        )];
        let contents = vec![CreativeItemData::with_group(ItemData::new(200, 32, 0), 2, 1)];
        let packet = CreativeContentPacket::with_groups(groups, contents);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        let mut pre_v2168 = BytesMut::new();
        packet.serialize(&mut pre_v2168, 776).unwrap();
        // Category shrinks from a 4-byte LE int to a single byte.
        assert_eq!(buf.len(), pre_v2168.len() - 3);

        let mut read_buf = buf.freeze();
        let decoded = CreativeContentPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());

        assert_eq!(decoded.groups[0].category, CreativeItemCategory::Nature);
        assert_eq!(decoded.groups[0].name, "Nature");
        assert_eq!(decoded.contents[0].group_id, 1);
    }

    #[test]
    fn test_v2168_shield_creative_item_carries_blocking_ticks() {
        // `writeItemInstance` appends a little-endian blockingTicks long to the user-data blob
        // of - and only of - the item whose definition identifier is `minecraft:shield`
        // (`BLOCKING_ID`). The blob's varint length prefix must grow with it, otherwise a
        // conforming reader consumes the 8 bytes it is owed from the *next* item and the rest
        // of the list decodes as garbage until it runs off the end of the packet.
        let mut shield = ItemData::new(387, 1, 0);
        shield.has_blocking_ticks = true;
        let plain = ItemData::new(388, 1, 0);

        let packet = CreativeContentPacket::with_groups(
            Vec::new(),
            vec![
                CreativeItemData::with_group(shield, 1, 4),
                CreativeItemData::with_group(plain, 2, 4),
            ],
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2168).unwrap();

        assert_eq!(
            buf.as_ref(),
            &[
                0x00, // groups: varuint 0
                0x02, // contents: varuint 2
                // --- shield ---
                0x01, // netId 1
                0x86, 0x06, // runtimeId zigzag varint 387
                0x01, 0x00, // count u16 LE 1
                0x00, // damage varuint 0
                0x00, // blockRuntimeId zigzag varint 0
                0x12, // user-data length varuint 18 (10 + 8 blockingTicks)
                0x00, 0x00, // no NBT
                0x00, 0x00, 0x00, 0x00, // canPlace count i32 LE 0
                0x00, 0x00, 0x00, 0x00, // canBreak count i32 LE 0
                0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, // blockingTicks i64 LE 0
                0x04, // groupId 4
                // --- non-shield: identical shape, 10-byte blob, no trailing long ---
                0x02, // netId 2
                0x88, 0x06, // runtimeId zigzag varint 388
                0x01, 0x00, 0x00, 0x00, //
                0x0a, // user-data length varuint 10
                0x00, 0x00, //
                0x00, 0x00, 0x00, 0x00, //
                0x00, 0x00, 0x00, 0x00, //
                0x04, // groupId 4
            ][..]
        );

        let mut read_buf = buf.freeze();
        let decoded = CreativeContentPacket::deserialize(&mut read_buf, 2168).unwrap();
        assert!(read_buf.is_empty());
        assert!(decoded.contents[0].item.has_blocking_ticks);
        assert!(!decoded.contents[1].item.has_blocking_ticks);
    }

    #[test]
    fn test_v776_item_instance_ignores_embedded_item_net_id() {
        // Regression test for the writeItemInstance bug: real creative item data (see
        // registry/populator/item.rs in geyserite-core) sets a nonzero `net_id` on the
        // *embedded* ItemData for every single item (not just on CreativeItemData::net_id).
        // writeCreativeItem/writeCreativeGroup serialize that embedded item via
        // writeItemInstance, which has no hasNetId/netId field at all - so this must not
        // corrupt the wire format regardless of what the embedded item's net_id is set to.
        let mut icon = ItemData::new(1, 1, 0);
        icon.net_id = 7;
        let groups = vec![CreativeItemGroup::new(CreativeItemCategory::Construction, "Blocks", icon)];

        let mut embedded_item = ItemData::new(100, 64, 0);
        embedded_item.net_id = 55;
        embedded_item.can_place = vec!["minecraft:stone".to_string()];
        let contents = vec![CreativeItemData::with_group(embedded_item, 1, 1)];

        let packet = CreativeContentPacket::with_groups(groups, contents);

        // Use a real supported protocol version (this project's SUPPORTED_PROTOCOLS is 662..924)
        // to exercise the actual dispatch path production traffic takes.
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 924).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CreativeContentPacket::deserialize(&mut read_buf, 924).unwrap();

        assert_eq!(decoded.groups.len(), 1);
        assert_eq!(decoded.groups[0].icon.runtime_id, 1);
        // writeItemInstance never carries a netId - round-tripping must not preserve it.
        assert_eq!(decoded.groups[0].icon.net_id, 0);

        assert_eq!(decoded.contents.len(), 1);
        assert_eq!(decoded.contents[0].net_id, 1); // CreativeItemData::net_id IS a VarInt on the wire
        assert_eq!(decoded.contents[0].item.runtime_id, 100);
        assert_eq!(decoded.contents[0].item.can_place, vec!["minecraft:stone".to_string()]);
        assert_eq!(decoded.contents[0].item.net_id, 0); // embedded item's netId is never on the wire
        assert_eq!(decoded.contents[0].group_id, 1);
    }

    #[test]
    fn test_v407_does_not_have_groups() {
        // Even if packet has groups, v407 format doesn't serialize them
        let groups = vec![CreativeItemGroup::new(
            CreativeItemCategory::Items,
            "Test",
            ItemData::air(),
        )];
        let contents = vec![CreativeItemData::with_group(
            ItemData::new(50, 1, 0),
            1,
            1,
        )];
        let packet = CreativeContentPacket::with_groups(groups, contents);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = CreativeContentPacket::deserialize(&mut read_buf, 407).unwrap();

        // v407 doesn't have groups
        assert!(decoded.groups.is_empty());
        assert_eq!(decoded.contents.len(), 1);
        // group_id is not serialized in v407, so it should be 0
        assert_eq!(decoded.contents[0].group_id, 0);
    }
}
