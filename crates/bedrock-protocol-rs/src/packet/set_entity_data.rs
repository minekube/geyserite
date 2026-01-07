//! SetEntityDataPacket - updates entity metadata
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetEntityDataPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetEntityDataPacket.java
//!
//! Serializers: v291, v419, v557
//!
//! Packet ID: 39
//!
//! ## Version History
//! - v291: runtimeEntityId + metadata
//! - v419: Added tick at the end
//! - v557: Added properties, tick comes after properties

use bytes::{ Bytes, BytesMut};
use std::any::Any;

use crate::packet::add_entity::EntityProperties;
use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{EntityDataMap, ProtocolError, VarIntRead, VarIntWrite};

/// Packet ID: 39
///
/// Updates entity metadata (display name, health bar, flags, etc.)
///
/// ## Version History
/// - v291: runtimeEntityId + metadata
/// - v419: Added tick at the end
/// - v557: Added properties, tick comes after properties
#[derive(Debug, Clone, Default)]
pub struct SetEntityDataPacket {
    /// Runtime entity ID of the entity to update
    pub runtime_entity_id: u64,
    /// Entity metadata (EntityDataMap)
    /// Contains flags, name, health bar, custom data, etc.
    pub metadata: EntityDataMap,
    /// Game tick when the update occurred (v419+)
    pub tick: u64,
    /// Entity properties (v557+)
    pub properties: EntityProperties,
}

impl SetEntityDataPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 39;

    /// Create a new SetEntityDataPacket
    pub fn new(runtime_entity_id: u64) -> Self {
        Self {
            runtime_entity_id,
            metadata: EntityDataMap::default(),
            tick: 0,
            properties: EntityProperties::default(),
        }
    }

    /// Set the metadata
    pub fn with_metadata(mut self, metadata: EntityDataMap) -> Self {
        self.metadata = metadata;
        self
    }

    /// Set the tick
    pub fn with_tick(mut self, tick: u64) -> Self {
        self.tick = tick;
        self
    }
}

impl BedrockPacket for SetEntityDataPacket {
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

impl VersionedPacket for SetEntityDataPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        // Runtime entity ID (unsigned VarLong)
        buf.write_unsigned_var_long(self.runtime_entity_id);

        // Metadata (EntityDataMap)
        self.metadata.serialize(buf, version);

        // v557+: Properties come before tick
        if version >= 557 {
            self.properties.serialize(buf);
        }

        // v419+: Tick at the end
        if version >= 419 {
            buf.write_unsigned_var_long(self.tick);
        }

        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        // Runtime entity ID (unsigned VarLong)
        let runtime_entity_id = buf.read_unsigned_var_long()?;

        // Metadata (EntityDataMap)
        let metadata = EntityDataMap::deserialize(buf, version)?;

        // v557+: Properties come before tick
        let properties = if version >= 557 {
            EntityProperties::deserialize(buf)?
        } else {
            EntityProperties::default()
        };

        // v419+: Tick at the end
        let tick = if version >= 419 {
            buf.read_unsigned_var_long()?
        } else {
            0
        };

        Ok(Self {
            runtime_entity_id,
            metadata,
            tick,
            properties,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::add_entity::{EntityFloatProperty, EntityIntProperty};
    use crate::types::{EntityDataMap, EntityDataValue, EntityFlag};

    #[test]
    fn test_roundtrip_v291() {
        let mut metadata = EntityDataMap::default();
        metadata.set_flag(EntityFlag::OnFire, true);
        metadata.entries.insert(4, EntityDataValue::String("TestEntity".to_string()));

        let packet = SetEntityDataPacket::new(12345)
            .with_metadata(metadata);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetEntityDataPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.runtime_entity_id, 12345);
        assert!(decoded.metadata.has_flag(EntityFlag::OnFire));
        assert_eq!(decoded.tick, 0); // Not present in v291
    }

    #[test]
    fn test_roundtrip_v419() {
        let mut metadata = EntityDataMap::default();
        metadata.set_flag(EntityFlag::Sneaking, true);

        let packet = SetEntityDataPacket::new(67890)
            .with_metadata(metadata)
            .with_tick(100);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 419).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetEntityDataPacket::deserialize(&mut read_buf, 419).unwrap();

        assert_eq!(decoded.runtime_entity_id, 67890);
        assert!(decoded.metadata.has_flag(EntityFlag::Sneaking));
        assert_eq!(decoded.tick, 100);
    }

    #[test]
    fn test_roundtrip_v557() {
        let mut packet = SetEntityDataPacket::new(1000)
            .with_metadata(EntityDataMap::default())
            .with_tick(500);
        packet.properties.int_properties.push(EntityIntProperty { index: 0, value: 42 });
        packet.properties.float_properties.push(EntityFloatProperty { index: 1, value: 1.5 });

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 557).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetEntityDataPacket::deserialize(&mut read_buf, 557).unwrap();

        assert_eq!(decoded.runtime_entity_id, 1000);
        assert_eq!(decoded.tick, 500);
        assert_eq!(decoded.properties.int_properties.len(), 1);
        assert_eq!(decoded.properties.int_properties[0].value, 42);
        assert_eq!(decoded.properties.float_properties.len(), 1);
        assert!((decoded.properties.float_properties[0].value - 1.5).abs() < 0.001);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(SetEntityDataPacket::PACKET_ID, 39);
        assert_eq!(SetEntityDataPacket::packet_id(), 39);
    }
}
