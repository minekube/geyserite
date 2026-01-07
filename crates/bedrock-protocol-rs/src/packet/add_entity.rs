//! AddEntityPacket - spawns an entity in the world
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/AddEntityPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/AddEntityPacket.java
//!
//! Serializers: v291, v313, v534, v557
//!
//! Packet ID: 13
//!
//! ## Version History
//! - v291: entityType (unsigned VarInt)
//! - v313: Changed entityType to identifier (String)
//! - v534: Added bodyRotation
//! - v557: Added properties

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;

use crate::packet::set_entity_link::EntityLinkData;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{EntityDataMap, ProtocolError, VarIntRead, VarIntWrite};

/// Simple attribute data for AddEntity (simpler than UpdateAttributes)
/// Only name, min, max, value (v291-style)
#[derive(Debug, Clone, Default)]
pub struct SimpleAttributeData {
    /// Attribute name
    pub name: String,
    /// Minimum value
    pub minimum: f32,
    /// Maximum value
    pub maximum: f32,
    /// Current value
    pub value: f32,
}

impl SimpleAttributeData {
    /// Create a new simple attribute
    pub fn new(name: impl Into<String>, minimum: f32, maximum: f32, value: f32) -> Self {
        Self {
            name: name.into(),
            minimum,
            maximum,
            value,
        }
    }

    /// Serialize the attribute
    pub fn serialize(&self, buf: &mut BytesMut) {
        buf.write_string(&self.name);
        buf.put_f32_le(self.minimum);
        buf.put_f32_le(self.maximum);
        buf.put_f32_le(self.value);
    }

    /// Deserialize the attribute
    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        let name = buf.read_string()?;
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let minimum = buf.get_f32_le();
        let maximum = buf.get_f32_le();
        let value = buf.get_f32_le();
        Ok(Self { name, minimum, maximum, value })
    }
}

/// Entity property (int property)
#[derive(Debug, Clone, Default)]
pub struct EntityIntProperty {
    /// Property index
    pub index: u32,
    /// Property value
    pub value: i32,
}

/// Entity property (float property)
#[derive(Debug, Clone, Default)]
pub struct EntityFloatProperty {
    /// Property index
    pub index: u32,
    /// Property value
    pub value: f32,
}

/// Entity properties container
#[derive(Debug, Clone, Default)]
pub struct EntityProperties {
    /// Integer properties
    pub int_properties: Vec<EntityIntProperty>,
    /// Float properties
    pub float_properties: Vec<EntityFloatProperty>,
}

impl EntityProperties {
    /// Serialize entity properties
    pub fn serialize(&self, buf: &mut BytesMut) {
        // Int properties
        buf.write_unsigned_var_int(self.int_properties.len() as u32);
        for prop in &self.int_properties {
            buf.write_unsigned_var_int(prop.index);
            buf.write_var_int(prop.value);
        }

        // Float properties
        buf.write_unsigned_var_int(self.float_properties.len() as u32);
        for prop in &self.float_properties {
            buf.write_unsigned_var_int(prop.index);
            buf.put_f32_le(prop.value);
        }
    }

    /// Deserialize entity properties
    pub fn deserialize(buf: &mut Bytes) -> Result<Self, ProtocolError> {
        // Int properties
        let int_count = buf.read_unsigned_var_int()? as usize;
        let mut int_properties = Vec::with_capacity(int_count);
        for _ in 0..int_count {
            let index = buf.read_unsigned_var_int()?;
            let value = buf.read_var_int()?;
            int_properties.push(EntityIntProperty { index, value });
        }

        // Float properties
        let float_count = buf.read_unsigned_var_int()? as usize;
        let mut float_properties = Vec::with_capacity(float_count);
        for _ in 0..float_count {
            let index = buf.read_unsigned_var_int()?;
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let value = buf.get_f32_le();
            float_properties.push(EntityFloatProperty { index, value });
        }

        Ok(Self { int_properties, float_properties })
    }
}

/// Packet ID: 13
///
/// Spawns an entity in the world. Used for all non-player entities (mobs, items, etc.)
///
/// ## Version History
/// - v291: Uses entityType (unsigned VarInt)
/// - v313: Uses identifier (String) instead of entityType
/// - v534: Added bodyRotation
/// - v557: Added properties
#[derive(Debug, Clone, Default)]
pub struct AddEntityPacket {
    /// Unique entity ID (persistent across chunks)
    pub unique_entity_id: i64,
    /// Runtime entity ID (session-specific)
    pub runtime_entity_id: u64,
    /// Entity type identifier (v313+: string like "minecraft:zombie")
    pub identifier: String,
    /// Entity type ID (v291 only, before v313)
    pub entity_type: u32,
    /// Entity position
    pub position: (f32, f32, f32),
    /// Entity velocity/motion
    pub motion: (f32, f32, f32),
    /// Entity rotation (pitch, yaw)
    pub rotation: (f32, f32),
    /// Head rotation (yaw) - always present
    pub head_rotation: f32,
    /// Body rotation (v534+)
    pub body_rotation: f32,
    /// Entity attributes (health, speed, etc.)
    pub attributes: Vec<SimpleAttributeData>,
    /// Entity metadata (EntityDataMap)
    pub metadata: EntityDataMap,
    /// Entity properties (v557+)
    pub properties: EntityProperties,
    /// Entity links (riding, leashing, etc.)
    pub entity_links: Vec<EntityLinkData>,
}

impl AddEntityPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 13;

    /// Create a new AddEntityPacket
    pub fn new(unique_entity_id: i64, runtime_entity_id: u64, identifier: impl Into<String>) -> Self {
        Self {
            unique_entity_id,
            runtime_entity_id,
            identifier: identifier.into(),
            entity_type: 0,
            position: (0.0, 0.0, 0.0),
            motion: (0.0, 0.0, 0.0),
            rotation: (0.0, 0.0),
            head_rotation: 0.0,
            body_rotation: 0.0,
            attributes: Vec::new(),
            metadata: EntityDataMap::default(),
            properties: EntityProperties::default(),
            entity_links: Vec::new(),
        }
    }

    /// Set entity position
    pub fn with_position(mut self, x: f32, y: f32, z: f32) -> Self {
        self.position = (x, y, z);
        self
    }

    /// Set entity rotation
    pub fn with_rotation(mut self, pitch: f32, yaw: f32) -> Self {
        self.rotation = (pitch, yaw);
        self
    }
}

impl BedrockPacket for AddEntityPacket {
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

impl VersionedPacket for AddEntityPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Unique entity ID (signed VarLong)
        buf.write_var_long(self.unique_entity_id);
        // Runtime entity ID (unsigned VarLong)
        buf.write_unsigned_var_long(self.runtime_entity_id);

        if version < 313 {
            // v291: entity type as unsigned VarInt
            buf.write_unsigned_var_int(self.entity_type);
        } else {
            // v313+: identifier as string
            buf.write_string(&self.identifier);
        }

        // Position (Vector3f)
        buf.put_f32_le(self.position.0);
        buf.put_f32_le(self.position.1);
        buf.put_f32_le(self.position.2);

        // Motion (Vector3f)
        buf.put_f32_le(self.motion.0);
        buf.put_f32_le(self.motion.1);
        buf.put_f32_le(self.motion.2);

        // Rotation (Vector2f - pitch, yaw)
        buf.put_f32_le(self.rotation.0);
        buf.put_f32_le(self.rotation.1);

        // Head rotation
        buf.put_f32_le(self.head_rotation);

        // Body rotation (v534+)
        if version >= 534 {
            buf.put_f32_le(self.body_rotation);
        }

        // Attributes
        buf.write_unsigned_var_int(self.attributes.len() as u32);
        for attr in &self.attributes {
            attr.serialize(buf);
        }

        // Metadata (EntityDataMap)
        self.metadata.serialize(buf, version);

        // Properties (v557+)
        if version >= 557 {
            self.properties.serialize(buf);
        }

        // Entity links
        buf.write_unsigned_var_int(self.entity_links.len() as u32);
        for link in &self.entity_links {
            link.serialize(buf, version);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Unique entity ID (signed VarLong)
        let unique_entity_id = buf.read_var_long()?;
        // Runtime entity ID (unsigned VarLong)
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        let (identifier, entity_type) = if version < 313 {
            // v291: entity type as unsigned VarInt
            let entity_type = buf.read_unsigned_var_int()?;
            (String::new(), entity_type)
        } else {
            // v313+: identifier as string
            let identifier = buf.read_string()?;
            (identifier, 0)
        };

        // Position (Vector3f)
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let position = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());

        // Motion (Vector3f)
        if buf.remaining() < 12 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let motion = (buf.get_f32_le(), buf.get_f32_le(), buf.get_f32_le());

        // Rotation (Vector2f - pitch, yaw)
        if buf.remaining() < 8 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let rotation = (buf.get_f32_le(), buf.get_f32_le());

        // Head rotation
        if buf.remaining() < 4 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let head_rotation = buf.get_f32_le();

        // Body rotation (v534+)
        let body_rotation = if version >= 534 {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_f32_le()
        } else {
            0.0
        };

        // Attributes
        let attr_count = buf.read_unsigned_var_int()? as usize;
        let mut attributes = Vec::with_capacity(attr_count);
        for _ in 0..attr_count {
            attributes.push(SimpleAttributeData::deserialize(buf)?);
        }

        // Metadata (EntityDataMap)
        let metadata = EntityDataMap::deserialize(buf, version)?;

        // Properties (v557+)
        let properties = if version >= 557 {
            EntityProperties::deserialize(buf)?
        } else {
            EntityProperties::default()
        };

        // Entity links
        let link_count = buf.read_unsigned_var_int()? as usize;
        let mut entity_links = Vec::with_capacity(link_count);
        for _ in 0..link_count {
            entity_links.push(EntityLinkData::deserialize(buf, version)?);
        }

        Ok(Self {
            unique_entity_id,
            runtime_entity_id,
            identifier,
            entity_type,
            position,
            motion,
            rotation,
            head_rotation,
            body_rotation,
            attributes,
            metadata,
            properties,
            entity_links,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::set_entity_link::EntityLinkType;
    use crate::types::EntityDataMap;

    #[test]
    fn test_roundtrip_v291() {
        let packet = AddEntityPacket {
            unique_entity_id: 12345,
            runtime_entity_id: 67890,
            identifier: String::new(),
            entity_type: 32, // Zombie
            position: (100.0, 64.0, 200.0),
            motion: (0.1, 0.0, -0.1),
            rotation: (0.0, 90.0),
            head_rotation: 45.0,
            body_rotation: 0.0,
            attributes: vec![
                SimpleAttributeData::new("minecraft:health", 0.0, 20.0, 20.0),
            ],
            metadata: EntityDataMap::default(),
            properties: EntityProperties::default(),
            entity_links: vec![],
        };

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddEntityPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.unique_entity_id, 12345);
        assert_eq!(decoded.runtime_entity_id, 67890);
        assert_eq!(decoded.entity_type, 32);
        assert_eq!(decoded.position, (100.0, 64.0, 200.0));
        assert_eq!(decoded.rotation, (0.0, 90.0));
        assert_eq!(decoded.head_rotation, 45.0);
        assert_eq!(decoded.attributes.len(), 1);
    }

    #[test]
    fn test_roundtrip_v313() {
        let packet = AddEntityPacket::new(100, 200, "minecraft:creeper")
            .with_position(10.0, 20.0, 30.0)
            .with_rotation(15.0, 180.0);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 313).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddEntityPacket::deserialize(&mut read_buf, 313).unwrap();

        assert_eq!(decoded.unique_entity_id, 100);
        assert_eq!(decoded.runtime_entity_id, 200);
        assert_eq!(decoded.identifier, "minecraft:creeper");
        assert_eq!(decoded.position, (10.0, 20.0, 30.0));
        assert_eq!(decoded.rotation, (15.0, 180.0));
    }

    #[test]
    fn test_roundtrip_v534() {
        let mut packet = AddEntityPacket::new(1, 2, "minecraft:pig");
        packet.head_rotation = 30.0;
        packet.body_rotation = 60.0;

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 534).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddEntityPacket::deserialize(&mut read_buf, 534).unwrap();

        assert_eq!(decoded.head_rotation, 30.0);
        assert_eq!(decoded.body_rotation, 60.0);
    }

    #[test]
    fn test_roundtrip_v557() {
        let mut packet = AddEntityPacket::new(1, 2, "minecraft:cow");
        packet.properties.int_properties.push(EntityIntProperty { index: 0, value: 42 });
        packet.properties.float_properties.push(EntityFloatProperty { index: 1, value: 3.14 });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 557).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddEntityPacket::deserialize(&mut read_buf, 557).unwrap();

        assert_eq!(decoded.properties.int_properties.len(), 1);
        assert_eq!(decoded.properties.int_properties[0].value, 42);
        assert_eq!(decoded.properties.float_properties.len(), 1);
        assert!((decoded.properties.float_properties[0].value - 3.14).abs() < 0.001);
    }

    #[test]
    fn test_with_entity_links() {
        let mut packet = AddEntityPacket::new(1, 2, "minecraft:horse");
        packet.entity_links.push(EntityLinkData::new(1, 100, EntityLinkType::Rider));

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 486).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = AddEntityPacket::deserialize(&mut read_buf, 486).unwrap();

        assert_eq!(decoded.entity_links.len(), 1);
        assert_eq!(decoded.entity_links[0].from, 1);
        assert_eq!(decoded.entity_links[0].to, 100);
        assert_eq!(decoded.entity_links[0].link_type, EntityLinkType::Rider);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(AddEntityPacket::PACKET_ID, 13);
        assert_eq!(AddEntityPacket::packet_id(), 13);
    }
}
