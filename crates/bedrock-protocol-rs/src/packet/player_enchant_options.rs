//! Player enchant options packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerEnchantOptionsPacket.java
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v407/serializer/PlayerEnchantOptionsSerializer_v407.java
//!
//! Sent by the server to provide enchantment options when a player uses an enchanting table.

use bytes::{Bytes, BytesMut, Buf, BufMut};
use std::any::Any;

use crate::types::{ProtocolError, VarIntRead, VarIntWrite};
use super::{BedrockPacket, BedrockPacketType, VersionedPacket};

/// Single enchantment data
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/EnchantData.java
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct EnchantData {
    /// Enchantment type ID
    pub enchant_type: u32,
    /// Enchantment level
    pub level: u8,
}

impl EnchantData {
    /// Create new enchant data
    pub fn new(enchant_type: u32, level: u8) -> Self {
        Self { enchant_type, level }
    }

    /// Serialize enchant data
    pub fn serialize(&self, buf: &mut BytesMut, version: i32) {
        if version >= 975 {
            buf.write_unsigned_var_int(self.enchant_type);
        } else {
            // Matches ByteBuf.writeByte(int) in PlayerEnchantOptionsSerializer_v407.
            buf.put_u8(self.enchant_type as u8);
        }
        buf.put_u8(self.level);
    }

    /// Deserialize enchant data
    pub fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let enchant_type = if version >= 975 {
            buf.read_unsigned_var_int()?
        } else {
            if !buf.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_u8() as u32
        };
        if !buf.has_remaining() {
            return Err(ProtocolError::BufferUnderflow);
        }
        Ok(Self {
            enchant_type,
            level: buf.get_u8(),
        })
    }
}

/// Enchantment option data
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/inventory/EnchantOptionData.java
#[derive(Debug, Clone, Default)]
pub struct EnchantOptionData {
    /// XP cost required for this enchantment option
    pub cost: u32,
    /// Primary enchantment slot (0, 1, or 2)
    pub primary_slot: i32,
    /// First set of enchantments
    pub enchants0: Vec<EnchantData>,
    /// Second set of enchantments
    pub enchants1: Vec<EnchantData>,
    /// Third set of enchantments
    pub enchants2: Vec<EnchantData>,
    /// Display name for the enchantment option
    pub enchant_name: String,
    /// Network ID for this enchantment option
    pub enchant_net_id: u32,
}

impl EnchantOptionData {
    /// Create new enchant option data
    pub fn new(
        cost: u32,
        primary_slot: i32,
        enchants0: Vec<EnchantData>,
        enchants1: Vec<EnchantData>,
        enchants2: Vec<EnchantData>,
        enchant_name: String,
        enchant_net_id: u32,
    ) -> Self {
        Self {
            cost,
            primary_slot,
            enchants0,
            enchants1,
            enchants2,
            enchant_name,
            enchant_net_id,
        }
    }

    /// Serialize enchant option data
    pub fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 975 {
            buf.put_u8(u8::try_from(self.cost).map_err(|_| {
                ProtocolError::SerializeError("v975 enchantment cost exceeds u8".into())
            })?);
        } else {
            buf.write_unsigned_var_int(self.cost);
        }
        buf.put_i32_le(self.primary_slot);

        // Write enchants0
        buf.write_unsigned_var_int(self.enchants0.len() as u32);
        for enchant in &self.enchants0 {
            enchant.serialize(buf, version);
        }

        // Write enchants1
        buf.write_unsigned_var_int(self.enchants1.len() as u32);
        for enchant in &self.enchants1 {
            enchant.serialize(buf, version);
        }

        // Write enchants2
        buf.write_unsigned_var_int(self.enchants2.len() as u32);
        for enchant in &self.enchants2 {
            enchant.serialize(buf, version);
        }

        buf.write_string(&self.enchant_name);
        buf.write_unsigned_var_int(self.enchant_net_id);
        Ok(())
    }

    /// Deserialize enchant option data
    pub fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let cost = if version >= 975 {
            if !buf.has_remaining() {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_u8() as u32
        } else {
            buf.read_unsigned_var_int()?
        };
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let primary_slot = buf.get_i32_le();

        // Read enchants0
        let enchants0_len = buf.read_unsigned_var_int()? as usize;
        let mut enchants0 = Vec::with_capacity(enchants0_len);
        for _ in 0..enchants0_len {
            enchants0.push(EnchantData::deserialize(buf, version)?);
        }

        // Read enchants1
        let enchants1_len = buf.read_unsigned_var_int()? as usize;
        let mut enchants1 = Vec::with_capacity(enchants1_len);
        for _ in 0..enchants1_len {
            enchants1.push(EnchantData::deserialize(buf, version)?);
        }

        // Read enchants2
        let enchants2_len = buf.read_unsigned_var_int()? as usize;
        let mut enchants2 = Vec::with_capacity(enchants2_len);
        for _ in 0..enchants2_len {
            enchants2.push(EnchantData::deserialize(buf, version)?);
        }

        let enchant_name = buf.read_string()?;
        let enchant_net_id = buf.read_unsigned_var_int()?;

        Ok(Self {
            cost,
            primary_slot,
            enchants0,
            enchants1,
            enchants2,
            enchant_name,
            enchant_net_id,
        })
    }
}

/// Player enchant options packet
///
/// Sent by the server to provide enchantment options when a player uses an enchanting table.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerEnchantOptionsPacket.java
#[derive(Debug, Clone, Default)]
pub struct PlayerEnchantOptionsPacket {
    /// The three enchantment options available at the table
    pub options: Vec<EnchantOptionData>,
}

impl PlayerEnchantOptionsPacket {
    /// Create a new empty packet
    pub fn new() -> Self {
        Self {
            options: Vec::new(),
        }
    }

    /// Create with options
    pub fn with_options(options: Vec<EnchantOptionData>) -> Self {
        Self { options }
    }
}

impl BedrockPacket for PlayerEnchantOptionsPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::PlayerEnchantOptions
    }

    fn as_any(&self) -> &dyn Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn Any {
        self
    }
}

impl VersionedPacket for PlayerEnchantOptionsPacket {
    fn packet_id() -> u32 {
        146
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Write options array
        buf.write_unsigned_var_int(self.options.len() as u32);
        for option in &self.options {
            option.serialize(buf, version)?;
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let options_len = buf.read_unsigned_var_int()? as usize;
        let mut options = Vec::with_capacity(options_len);
        for _ in 0..options_len {
            options.push(EnchantOptionData::deserialize(buf, version)?);
        }
        Ok(Self { options })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_enchant_data_roundtrip() {
        let data = EnchantData::new(1, 3);
        let mut buf = BytesMut::new();
        data.serialize(&mut buf, 944);

        let mut bytes = buf.freeze();
        let parsed = EnchantData::deserialize(&mut bytes, 944).unwrap();
        assert_eq!(data, parsed);
    }

    #[test]
    fn test_empty_packet_roundtrip() {
        let packet = PlayerEnchantOptionsPacket::new();
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 662).unwrap();

        let mut bytes = buf.freeze();
        let parsed = PlayerEnchantOptionsPacket::deserialize(&mut bytes, 662).unwrap();
        assert_eq!(parsed.options.len(), 0);
    }

    #[test]
    fn test_packet_with_options() {
        let option = EnchantOptionData::new(
            10,
            1,
            vec![EnchantData::new(16, 3)], // Sharpness III
            vec![],
            vec![EnchantData::new(34, 1)], // Unbreaking I
            "Sharpness".to_string(),
            1,
        );
        let packet = PlayerEnchantOptionsPacket::with_options(vec![option]);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 662).unwrap();

        let mut bytes = buf.freeze();
        let parsed = PlayerEnchantOptionsPacket::deserialize(&mut bytes, 662).unwrap();
        assert_eq!(parsed.options.len(), 1);
        assert_eq!(parsed.options[0].cost, 10);
        assert_eq!(parsed.options[0].primary_slot, 1);
        assert_eq!(parsed.options[0].enchants0.len(), 1);
        assert_eq!(parsed.options[0].enchants0[0].enchant_type, 16);
        assert_eq!(parsed.options[0].enchant_name, "Sharpness");
    }

    #[test]
    fn v975_uses_byte_cost_and_varint_enchantment_type() {
        let packet = PlayerEnchantOptionsPacket::with_options(vec![EnchantOptionData::new(
            42,
            1,
            vec![EnchantData::new(300, 3)],
            vec![],
            vec![],
            "test".into(),
            7,
        )]);

        let mut v944 = BytesMut::new();
        packet.serialize(&mut v944, 944).unwrap();
        let mut v975 = BytesMut::new();
        packet.serialize(&mut v975, 975).unwrap();
        assert_ne!(v944, v975);

        let decoded = PlayerEnchantOptionsPacket::deserialize(&mut v975.freeze(), 975).unwrap();
        assert_eq!(decoded.options[0].cost, 42);
        assert_eq!(decoded.options[0].enchants0[0].enchant_type, 300);
    }
}
