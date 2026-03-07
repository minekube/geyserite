//! Item component packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ItemComponentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ItemComponentPacket.java
//!
//! Serializers: v419, v776
//!
//! Packet ID: 162 (since v419)
//!
//! Version History:
//! - v419: identifier + componentData (NBT)
//! - v776: identifier + runtimeId + componentBased + version + componentData (NBT)

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::nbt::{read_network_nbt_compound_raw, write_network_nbt_compound_raw};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Item version enum
///
/// Ported from: ItemVersion.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum ItemVersion {
    #[default]
    Legacy = 0,
    DataDriven = 1,
    None = 2,
}

impl ItemVersion {
    pub fn from_ordinal(ordinal: i32) -> Self {
        match ordinal {
            0 => Self::Legacy,
            1 => Self::DataDriven,
            2 => Self::None,
            _ => Self::Legacy,
        }
    }

    pub fn ordinal(&self) -> i32 {
        *self as i32
    }
}

/// Item definition with component data
///
/// Ported from: SimpleItemDefinition.java
#[derive(Debug, Clone, Default)]
pub struct ItemDefinition {
    /// Item identifier (e.g., "minecraft:diamond_sword")
    pub identifier: String,
    /// Runtime ID (v776+)
    pub runtime_id: i16,
    /// Item version (v776+)
    pub version: ItemVersion,
    /// Whether item is component-based (v776+)
    pub component_based: bool,
    /// Component data as raw NBT bytes for efficient roundtrip serialization.
    /// Stores the complete NBT compound tag in Bedrock Little-Endian format.
    pub component_data: Vec<u8>,
}

impl ItemDefinition {
    /// Create a new item definition
    pub fn new(identifier: impl Into<String>) -> Self {
        Self {
            identifier: identifier.into(),
            runtime_id: 0,
            version: ItemVersion::Legacy,
            component_based: true,
            component_data: Vec::new(),
        }
    }

    /// Create with component data
    pub fn with_data(identifier: impl Into<String>, component_data: Vec<u8>) -> Self {
        Self {
            identifier: identifier.into(),
            runtime_id: 0,
            version: ItemVersion::Legacy,
            component_based: true,
            component_data,
        }
    }
}

/// Packet ID: 162
///
/// Sent to define custom component items added to the game.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/ItemComponentPacket.java
#[derive(Debug, Clone, Default)]
pub struct ItemComponentPacket {
    /// List of item definitions with component data
    pub items: Vec<ItemDefinition>,
}

impl ItemComponentPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 162;

    /// Create a new empty ItemComponentPacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Create with items
    pub fn with_items(items: Vec<ItemDefinition>) -> Self {
        Self { items }
    }
}

impl BedrockPacket for ItemComponentPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::Unknown // ItemComponent not in enum yet
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for ItemComponentPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_int(self.items.len() as u32);

        for item in &self.items {
            buf.write_string(&item.identifier);

            if version >= 776 {
                buf.put_i16_le(item.runtime_id);
                buf.write_bool(item.component_based);
                buf.write_var_int(item.version.ordinal());
            }

            // Write NBT data in network format (empty compound if none)
            write_network_nbt_compound_raw(buf, &item.component_data);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let count = buf.read_unsigned_var_int()? as usize;
        let mut items = Vec::with_capacity(count);

        for _ in 0..count {
            let identifier = buf.read_string()?;

            let (runtime_id, component_based, item_version) = if version >= 776 {
                let rid = buf.get_i16_le();
                let comp = buf.read_bool()?;
                let ver = ItemVersion::from_ordinal(buf.read_var_int()?);
                (rid, comp, ver)
            } else {
                (0, true, ItemVersion::Legacy)
            };

            // Read NBT data in network format, preserving raw bytes
            let component_data = read_network_nbt_compound_raw(buf)?;

            items.push(ItemDefinition {
                identifier,
                runtime_id,
                version: item_version,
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

    #[test]
    fn test_item_version() {
        assert_eq!(ItemVersion::from_ordinal(0), ItemVersion::Legacy);
        assert_eq!(ItemVersion::from_ordinal(1), ItemVersion::DataDriven);
        assert_eq!(ItemVersion::from_ordinal(2), ItemVersion::None);
        assert_eq!(ItemVersion::Legacy.ordinal(), 0);
    }

    #[test]
    fn test_roundtrip_v419_empty() {
        let packet = ItemComponentPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemComponentPacket::deserialize(&mut read_buf, 419).unwrap();

        assert!(decoded.items.is_empty());
    }

    #[test]
    fn test_roundtrip_v419_with_item() {
        let packet = ItemComponentPacket::with_items(vec![
            ItemDefinition::new("minecraft:custom_item"),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemComponentPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.items.len(), 1);
        assert_eq!(decoded.items[0].identifier, "minecraft:custom_item");
    }

    #[test]
    fn test_roundtrip_v776() {
        let packet = ItemComponentPacket::with_items(vec![
            ItemDefinition {
                identifier: "minecraft:super_sword".to_string(),
                runtime_id: 500,
                version: ItemVersion::DataDriven,
                component_based: true,
                component_data: Vec::new(),
            },
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 776).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemComponentPacket::deserialize(&mut read_buf, 776).unwrap();

        assert_eq!(decoded.items.len(), 1);
        assert_eq!(decoded.items[0].identifier, "minecraft:super_sword");
        assert_eq!(decoded.items[0].runtime_id, 500);
        assert!(decoded.items[0].component_based);
        assert_eq!(decoded.items[0].version, ItemVersion::DataDriven);
    }

    #[test]
    fn test_multiple_items() {
        let packet = ItemComponentPacket::with_items(vec![
            ItemDefinition::new("minecraft:item_a"),
            ItemDefinition::new("minecraft:item_b"),
            ItemDefinition::new("minecraft:item_c"),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemComponentPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.items.len(), 3);
        assert_eq!(decoded.items[0].identifier, "minecraft:item_a");
        assert_eq!(decoded.items[1].identifier, "minecraft:item_b");
        assert_eq!(decoded.items[2].identifier, "minecraft:item_c");
    }

    #[test]
    fn test_nbt_roundtrip() {
        // Item with actual NBT component data in network format (VarInt string lengths)
        let nbt_data = vec![
            10,       // Compound tag
            0,        // Empty root name (VarInt length = 0)
            3,        // Int tag
            6,        // Name length = 6 (VarInt)
            b'd', b'a', b'm', b'a', b'g', b'e', // Name = "damage"
            10, 0, 0, 0, // Value = 10 (LE i32)
            0,        // End tag
        ];

        let packet = ItemComponentPacket::with_items(vec![
            ItemDefinition::with_data("minecraft:test_sword", nbt_data.clone()),
        ]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = ItemComponentPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.items.len(), 1);
        assert_eq!(decoded.items[0].identifier, "minecraft:test_sword");
        assert_eq!(decoded.items[0].component_data, nbt_data);
    }
}
