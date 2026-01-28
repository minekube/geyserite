//! TrimDataPacket - armor trim patterns and materials data
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/TrimDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/TrimDataPacket.java
//!
//! Serializers: v582
//!
//! Packet ID: 302
//!
//! This packet was added in 1.19.80 (v582) for armor trim customization.

use bytes::{Bytes, BytesMut};
use std::any::Any;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Armor trim pattern data
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/TrimPattern.java
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrimPattern {
    /// The item name associated with this pattern (e.g., "minecraft:coast_armor_trim_smithing_template")
    pub item_name: String,
    /// The pattern identifier (e.g., "coast")
    pub pattern_id: String,
}

impl TrimPattern {
    /// Create a new TrimPattern
    pub fn new(item_name: String, pattern_id: String) -> Self {
        Self { item_name, pattern_id }
    }

    /// Serialize the pattern
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_string(&self.item_name);
        buf.write_string(&self.pattern_id);
    }

    /// Deserialize the pattern
    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let item_name = buf.read_string()?;
        let pattern_id = buf.read_string()?;
        Ok(Self { item_name, pattern_id })
    }
}

/// Armor trim material data
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/TrimMaterial.java
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TrimMaterial {
    /// The material identifier (e.g., "gold")
    pub material_id: String,
    /// The color code for this material (e.g., "#DEB12D")
    pub color: String,
    /// The item name associated with this material (e.g., "minecraft:gold_ingot")
    pub item_name: String,
}

impl TrimMaterial {
    /// Create a new TrimMaterial
    pub fn new(material_id: String, color: String, item_name: String) -> Self {
        Self { material_id, color, item_name }
    }

    /// Serialize the material
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_string(&self.material_id);
        buf.write_string(&self.color);
        buf.write_string(&self.item_name);
    }

    /// Deserialize the material
    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let material_id = buf.read_string()?;
        let color = buf.read_string()?;
        let item_name = buf.read_string()?;
        Ok(Self { material_id, color, item_name })
    }
}

/// Packet ID: 302
///
/// Contains armor trim pattern and material data for customization.
/// Added in 1.19.80 (v582).
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/TrimDataPacket.java
#[derive(Debug, Clone, Default)]
pub struct TrimDataPacket {
    /// Available trim patterns
    pub patterns: Vec<TrimPattern>,
    /// Available trim materials
    pub materials: Vec<TrimMaterial>,
}

impl TrimDataPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 302;

    /// Create a new TrimDataPacket
    pub fn new() -> Self {
        Self::default()
    }
}

impl BedrockPacket for TrimDataPacket {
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

impl VersionedPacket for TrimDataPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Patterns array
        buf.write_unsigned_var_int(self.patterns.len() as u32);
        for pattern in &self.patterns {
            pattern.serialize(buf);
        }

        // Materials array
        buf.write_unsigned_var_int(self.materials.len() as u32);
        for material in &self.materials {
            material.serialize(buf);
        }

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Patterns array
        let pattern_count = buf.read_unsigned_var_int()? as usize;
        let mut patterns = Vec::with_capacity(pattern_count.min(256));
        for _ in 0..pattern_count.min(256) {
            patterns.push(TrimPattern::deserialize(buf)?);
        }

        // Materials array
        let material_count = buf.read_unsigned_var_int()? as usize;
        let mut materials = Vec::with_capacity(material_count.min(256));
        for _ in 0..material_count.min(256) {
            materials.push(TrimMaterial::deserialize(buf)?);
        }

        Ok(Self { patterns, materials })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_packet_id() {
        // Packet ID 302 from CloudburstMC/Protocol v582
        assert_eq!(TrimDataPacket::packet_id(), 302);
    }

    #[test]
    fn test_roundtrip() {
        let packet = TrimDataPacket {
            patterns: vec![
                TrimPattern::new(
                    "minecraft:coast_armor_trim_smithing_template".to_string(),
                    "coast".to_string(),
                ),
                TrimPattern::new(
                    "minecraft:dune_armor_trim_smithing_template".to_string(),
                    "dune".to_string(),
                ),
            ],
            materials: vec![
                TrimMaterial::new(
                    "gold".to_string(),
                    "#DEB12D".to_string(),
                    "minecraft:gold_ingot".to_string(),
                ),
                TrimMaterial::new(
                    "iron".to_string(),
                    "#ECECEC".to_string(),
                    "minecraft:iron_ingot".to_string(),
                ),
            ],
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 582).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = TrimDataPacket::deserialize(&mut read_buf, 582).unwrap();

        assert_eq!(decoded.patterns.len(), 2);
        assert_eq!(decoded.patterns[0].item_name, "minecraft:coast_armor_trim_smithing_template");
        assert_eq!(decoded.patterns[0].pattern_id, "coast");
        assert_eq!(decoded.patterns[1].item_name, "minecraft:dune_armor_trim_smithing_template");
        assert_eq!(decoded.patterns[1].pattern_id, "dune");

        assert_eq!(decoded.materials.len(), 2);
        assert_eq!(decoded.materials[0].material_id, "gold");
        assert_eq!(decoded.materials[0].color, "#DEB12D");
        assert_eq!(decoded.materials[0].item_name, "minecraft:gold_ingot");
    }

    #[test]
    fn test_empty() {
        let packet = TrimDataPacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 582).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = TrimDataPacket::deserialize(&mut read_buf, 582).unwrap();

        assert!(decoded.patterns.is_empty());
        assert!(decoded.materials.is_empty());
    }
}
