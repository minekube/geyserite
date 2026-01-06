//! Update attributes packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateAttributesPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateAttributesPacket.java
//!
//! Packet ID: 29
//!
//! Updates entity attributes like health, hunger, movement speed, etc.

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Attribute modifier operation type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/attribute/AttributeOperation.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(i32)]
pub enum AttributeOperation {
    #[default]
    Addition = 0,
    MultiplyBase = 1,
    MultiplyTotal = 2,
    Cap = 3,
}

impl AttributeOperation {
    pub fn from_i32(value: i32) -> Self {
        match value {
            0 => AttributeOperation::Addition,
            1 => AttributeOperation::MultiplyBase,
            2 => AttributeOperation::MultiplyTotal,
            3 => AttributeOperation::Cap,
            _ => AttributeOperation::Addition,
        }
    }
}

/// Attribute modifier data (v544+)
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/attribute/AttributeModifierData.java
#[derive(Debug, Clone, Default)]
pub struct AttributeModifierData {
    /// Unique identifier for this modifier
    pub id: String,
    /// Display name of the modifier
    pub name: String,
    /// Amount to modify by
    pub amount: f32,
    /// Operation type
    pub operation: AttributeOperation,
    /// Operand value
    pub operand: i32,
    /// Whether this modifier should be serialized
    pub serializable: bool,
}

impl AttributeModifierData {
    /// Create a new AttributeModifierData
    pub fn new(
        id: impl Into<String>,
        name: impl Into<String>,
        amount: f32,
        operation: AttributeOperation,
        operand: i32,
        serializable: bool,
    ) -> Self {
        Self {
            id: id.into(),
            name: name.into(),
            amount,
            operation,
            operand,
            serializable,
        }
    }

    fn serialize(&self, buf: &mut BytesMut) {
        buf.write_string(&self.id);
        buf.write_string(&self.name);
        buf.put_f32_le(self.amount);
        buf.put_i32_le(self.operation as i32);
        buf.put_i32_le(self.operand);
        buf.put_u8(if self.serializable { 1 } else { 0 });
    }

    fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let id = buf.read_string()?;
        let name = buf.read_string()?;
        if buf.remaining() < 13 { // 4 + 4 + 4 + 1
            return Err(ProtocolError::BufferUnderflow);
        }
        let amount = buf.get_f32_le();
        let operation = AttributeOperation::from_i32(buf.get_i32_le());
        let operand = buf.get_i32_le();
        let serializable = buf.get_u8() != 0;

        Ok(Self {
            id,
            name,
            amount,
            operation,
            operand,
            serializable,
        })
    }
}

/// Attribute data for an entity
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/AttributeData.java
#[derive(Debug, Clone, Default)]
pub struct AttributeData {
    /// Attribute name (e.g., "minecraft:health")
    pub name: String,
    /// Current minimum value
    pub minimum: f32,
    /// Current maximum value
    pub maximum: f32,
    /// Current value
    pub value: f32,
    /// Default minimum value (v729+)
    pub default_minimum: f32,
    /// Default maximum value (v729+)
    pub default_maximum: f32,
    /// Default value
    pub default_value: f32,
    /// Attribute modifiers (v544+)
    pub modifiers: Vec<AttributeModifierData>,
}

impl AttributeData {
    /// Create a new AttributeData (v291-v543)
    pub fn new(
        name: impl Into<String>,
        minimum: f32,
        maximum: f32,
        value: f32,
        default_value: f32,
    ) -> Self {
        Self {
            name: name.into(),
            minimum,
            maximum,
            value,
            default_minimum: minimum,
            default_maximum: maximum,
            default_value,
            modifiers: Vec::new(),
        }
    }

    /// Create a new AttributeData with modifiers (v544-v728)
    pub fn with_modifiers(
        name: impl Into<String>,
        minimum: f32,
        maximum: f32,
        value: f32,
        default_value: f32,
        modifiers: Vec<AttributeModifierData>,
    ) -> Self {
        Self {
            name: name.into(),
            minimum,
            maximum,
            value,
            default_minimum: minimum,
            default_maximum: maximum,
            default_value,
            modifiers,
        }
    }

    /// Create a new AttributeData with all fields (v729+)
    pub fn full(
        name: impl Into<String>,
        minimum: f32,
        maximum: f32,
        value: f32,
        default_minimum: f32,
        default_maximum: f32,
        default_value: f32,
        modifiers: Vec<AttributeModifierData>,
    ) -> Self {
        Self {
            name: name.into(),
            minimum,
            maximum,
            value,
            default_minimum,
            default_maximum,
            default_value,
            modifiers,
        }
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) {
        buf.put_f32_le(self.minimum);
        buf.put_f32_le(self.maximum);
        buf.put_f32_le(self.value);

        // v729+ adds defaultMin and defaultMax before defaultValue
        if version >= 729 {
            buf.put_f32_le(self.default_minimum);
            buf.put_f32_le(self.default_maximum);
        }

        buf.put_f32_le(self.default_value);
        buf.write_string(&self.name);

        // v544+ adds modifiers
        if version >= 544 {
            buf.write_unsigned_var_int(self.modifiers.len() as u32);
            for modifier in &self.modifiers {
                modifier.serialize(buf);
            }
        }
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Base fields: min, max, val (12 bytes)
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let minimum = buf.get_f32_le();
        let maximum = buf.get_f32_le();
        let value = buf.get_f32_le();

        // v729+ adds defaultMin and defaultMax
        let (default_minimum, default_maximum) = if version >= 729 {
            if buf.remaining() < 8 {
                return Err(ProtocolError::BufferUnderflow);
            }
            (buf.get_f32_le(), buf.get_f32_le())
        } else {
            (minimum, maximum)
        };

        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let default_value = buf.get_f32_le();
        let name = buf.read_string()?;

        // v544+ adds modifiers
        let modifiers = if version >= 544 {
            let count = buf.read_unsigned_var_int()?;
            let mut modifiers = Vec::with_capacity(count as usize);
            for _ in 0..count {
                modifiers.push(AttributeModifierData::deserialize(buf)?);
            }
            modifiers
        } else {
            Vec::new()
        };

        Ok(Self {
            name,
            minimum,
            maximum,
            value,
            default_minimum,
            default_maximum,
            default_value,
            modifiers,
        })
    }
}

/// Packet ID: 29
///
/// Updates entity attributes like health, hunger, movement speed, etc.
///
/// ## Version History
/// - v291: Base format (runtimeEntityId, attributes)
/// - v419: Added tick field
/// - v544: Attributes now have modifiers
/// - v729: Attributes add defaultMin and defaultMax
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateAttributesPacket.java
#[derive(Debug, Clone, Default)]
pub struct UpdateAttributesPacket {
    /// The runtime entity ID
    pub runtime_entity_id: u64,
    /// List of attribute data
    pub attributes: Vec<AttributeData>,
    /// Game tick (v419+)
    pub tick: u64,
}

impl UpdateAttributesPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 29;

    /// Create a new UpdateAttributesPacket
    pub fn new(runtime_entity_id: u64) -> Self {
        Self {
            runtime_entity_id,
            attributes: Vec::new(),
            tick: 0,
        }
    }

    /// Add an attribute
    pub fn add_attribute(mut self, attribute: AttributeData) -> Self {
        self.attributes.push(attribute);
        self
    }

    /// Set the tick
    pub fn with_tick(mut self, tick: u64) -> Self {
        self.tick = tick;
        self
    }
}

impl VersionedPacket for UpdateAttributesPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // Write attributes array
        buf.write_unsigned_var_int(self.attributes.len() as u32);
        for attribute in &self.attributes {
            attribute.serialize(buf, version);
        }

        // v419+ adds tick
        if version >= 419 {
            buf.write_unsigned_var_long(self.tick);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        // Read attributes array
        let count = buf.read_unsigned_var_int()?;
        let mut attributes = Vec::with_capacity(count as usize);
        for _ in 0..count {
            attributes.push(AttributeData::deserialize(buf, version)?);
        }

        // v419+ adds tick
        let tick = if version >= 419 {
            buf.read_unsigned_var_long()?
        } else {
            0
        };

        Ok(Self {
            runtime_entity_id,
            attributes,
            tick,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v291() {
        let original = UpdateAttributesPacket::new(12345)
            .add_attribute(AttributeData::new("minecraft:health", 0.0, 20.0, 20.0, 20.0))
            .add_attribute(AttributeData::new("minecraft:movement", 0.0, 1.0, 0.1, 0.1));

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateAttributesPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert_eq!(decoded.attributes.len(), 2);
        assert_eq!(decoded.attributes[0].name, "minecraft:health");
        assert!((decoded.attributes[0].value - 20.0).abs() < 0.001);
        assert_eq!(decoded.tick, 0); // Not present in v291
    }

    #[test]
    fn test_roundtrip_v419_with_tick() {
        let original = UpdateAttributesPacket::new(999)
            .add_attribute(AttributeData::new("minecraft:health", 0.0, 20.0, 15.5, 20.0))
            .with_tick(12345678);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateAttributesPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.runtime_entity_id, 999);
        assert_eq!(decoded.attributes.len(), 1);
        assert!((decoded.attributes[0].value - 15.5).abs() < 0.001);
        assert_eq!(decoded.tick, 12345678);
    }

    #[test]
    fn test_roundtrip_v544_with_modifiers() {
        let modifier = AttributeModifierData::new(
            "effect.speed",
            "Speed Effect",
            0.2,
            AttributeOperation::MultiplyBase,
            1,
            true,
        );
        let attribute = AttributeData::with_modifiers(
            "minecraft:movement",
            0.0,
            1.0,
            0.1,
            0.1,
            vec![modifier],
        );

        let original = UpdateAttributesPacket::new(123)
            .add_attribute(attribute)
            .with_tick(100);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 544).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateAttributesPacket::deserialize(&mut read_buf, 544).unwrap();

        assert_eq!(decoded.attributes.len(), 1);
        assert_eq!(decoded.attributes[0].modifiers.len(), 1);
        assert_eq!(decoded.attributes[0].modifiers[0].id, "effect.speed");
        assert_eq!(decoded.attributes[0].modifiers[0].operation, AttributeOperation::MultiplyBase);
    }

    #[test]
    fn test_roundtrip_v729_full_defaults() {
        let attribute = AttributeData::full(
            "minecraft:health",
            5.0,  // current min
            30.0, // current max
            20.0, // value
            0.0,  // default min
            20.0, // default max
            20.0, // default value
            Vec::new(),
        );

        let original = UpdateAttributesPacket::new(555)
            .add_attribute(attribute)
            .with_tick(50);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 729).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateAttributesPacket::deserialize(&mut read_buf, 729).unwrap();

        assert_eq!(decoded.attributes.len(), 1);
        assert!((decoded.attributes[0].minimum - 5.0).abs() < 0.001);
        assert!((decoded.attributes[0].maximum - 30.0).abs() < 0.001);
        assert!((decoded.attributes[0].default_minimum - 0.0).abs() < 0.001);
        assert!((decoded.attributes[0].default_maximum - 20.0).abs() < 0.001);
    }

    #[test]
    fn test_empty_attributes() {
        let original = UpdateAttributesPacket::new(1);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateAttributesPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.runtime_entity_id, 1);
        assert!(decoded.attributes.is_empty());
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(UpdateAttributesPacket::packet_id(), 29);
    }
}
