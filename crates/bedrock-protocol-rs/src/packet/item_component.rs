//! Item component packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/ItemComponentPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/ItemComponentPacket.java
//!
//! Serializers: v419, v776
//!
//! Packet ID: 162 (since v419)
//!
//! Tier 2 packet: NBT component data, version-dependent format.
//!
//! Version History:
//! - v419: identifier + componentData (NBT)
//! - v776: identifier + runtimeId + componentBased + version + componentData (NBT)

use bytes::{Buf, BufMut, Bytes, BytesMut};

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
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
    /// Component data as raw NBT bytes
    /// In a full implementation, this would be parsed NBT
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

            // Write NBT data - always write (even if empty compound)
            if item.component_data.is_empty() {
                // Write empty NBT compound: type byte (10 = compound) + empty name + end tag (0)
                buf.put_u8(10); // Compound tag type
                buf.put_u16_le(0); // Empty name length
                buf.put_u8(0); // End tag
            } else {
                buf.extend_from_slice(&item.component_data);
            }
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

            // Read NBT data
            // For now, we just read the raw NBT bytes
            let component_data = Self::read_nbt_compound(buf)?;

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

impl ItemComponentPacket {
    /// Read a raw NBT compound tag from the buffer
    /// This is a simplified reader that just reads an empty compound tag
    /// A full implementation would use proper NBT parsing
    fn read_nbt_compound(buf: &mut Bytes) -> Result<Vec<u8>, ProtocolError> {
        if buf.remaining() < 1 {
            return Ok(Vec::new());
        }

        // Read tag type
        let tag_type = buf.get_u8();

        if tag_type != 10 {
            // Not a compound tag - might be 0 (end) or malformed
            return Ok(vec![tag_type]);
        }

        // Read name length (little-endian short)
        if buf.remaining() < 2 {
            return Err(ProtocolError::DeserializeError("Not enough data for NBT name length".into()));
        }
        let name_len = buf.get_u16_le() as usize;

        // Skip name
        if buf.remaining() < name_len {
            return Err(ProtocolError::DeserializeError("Not enough data for NBT name".into()));
        }
        buf.advance(name_len);

        // Read compound contents until END tag (0)
        Self::skip_compound_contents(buf)?;

        // Return empty compound data placeholder
        Ok(vec![10, 0, 0, 0]) // Compound type + empty name + end tag
    }

    /// Skip compound tag contents
    fn skip_compound_contents(buf: &mut Bytes) -> Result<(), ProtocolError> {
        loop {
            if buf.remaining() < 1 {
                return Err(ProtocolError::DeserializeError("Unexpected end of NBT data".into()));
            }

            let tag_type = buf.get_u8();

            if tag_type == 0 {
                // End tag
                break;
            }

            // Skip name
            if buf.remaining() < 2 {
                return Err(ProtocolError::DeserializeError("Not enough data for NBT tag name length".into()));
            }
            let name_len = buf.get_u16_le() as usize;
            if buf.remaining() < name_len {
                return Err(ProtocolError::DeserializeError("Not enough data for NBT tag name content".into()));
            }
            buf.advance(name_len);

            // Skip value based on type
            Self::skip_tag_value(buf, tag_type)?;
        }

        Ok(())
    }

    /// Skip a tag value based on its type
    fn skip_tag_value(buf: &mut Bytes, tag_type: u8) -> Result<(), ProtocolError> {
        match tag_type {
            0 => {} // End - nothing to skip
            1 => {
                if buf.remaining() < 1 { return Err(ProtocolError::BufferUnderflow); }
                buf.advance(1);
            } // Byte
            2 => {
                if buf.remaining() < 2 { return Err(ProtocolError::BufferUnderflow); }
                buf.advance(2);
            } // Short
            3 => {
                if buf.remaining() < 4 { return Err(ProtocolError::BufferUnderflow); }
                buf.advance(4);
            } // Int
            4 => {
                if buf.remaining() < 8 { return Err(ProtocolError::BufferUnderflow); }
                buf.advance(8);
            } // Long
            5 => {
                if buf.remaining() < 4 { return Err(ProtocolError::BufferUnderflow); }
                buf.advance(4);
            } // Float
            6 => {
                if buf.remaining() < 8 { return Err(ProtocolError::BufferUnderflow); }
                buf.advance(8);
            } // Double
            7 => {
                // Byte array
                if buf.remaining() < 4 { return Err(ProtocolError::BufferUnderflow); }
                let len = buf.get_i32_le() as usize;
                if buf.remaining() < len { return Err(ProtocolError::BufferUnderflow); }
                buf.advance(len);
            }
            8 => {
                // String
                if buf.remaining() < 2 { return Err(ProtocolError::BufferUnderflow); }
                let len = buf.get_u16_le() as usize;
                if buf.remaining() < len { return Err(ProtocolError::BufferUnderflow); }
                buf.advance(len);
            }
            9 => {
                // List
                if buf.remaining() < 5 { return Err(ProtocolError::BufferUnderflow); }
                let list_type = buf.get_u8();
                let count = buf.get_i32_le() as usize;
                for _ in 0..count {
                    Self::skip_tag_value(buf, list_type)?;
                }
            }
            10 => {
                // Compound
                Self::skip_compound_contents(buf)?;
            }
            11 => {
                // Int array
                if buf.remaining() < 4 { return Err(ProtocolError::BufferUnderflow); }
                let len = buf.get_i32_le() as usize;
                if buf.remaining() < len * 4 { return Err(ProtocolError::BufferUnderflow); }
                buf.advance(len * 4);
            }
            12 => {
                // Long array
                if buf.remaining() < 4 { return Err(ProtocolError::BufferUnderflow); }
                let len = buf.get_i32_le() as usize;
                if buf.remaining() < len * 8 { return Err(ProtocolError::BufferUnderflow); }
                buf.advance(len * 8);
            }
            _ => {
                return Err(ProtocolError::DeserializeError(format!("Unknown NBT tag type: {}", tag_type)));
            }
        }

        Ok(())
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
}
