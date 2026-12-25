//! Level event generic packet
//!
//! Triggers generic level events with NBT data payload.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelEventGenericPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LevelEventGenericPacket.java
//!
//! Serializers: v361
//!
//! Packet ID: 124

use std::any::Any;
use std::collections::HashMap;

use bytes::{Bytes, BytesMut};
use nbtx::Value;

use super::{
    level_event::LEVEL_EVENT_PARTICLE_TYPE, BedrockPacket, BedrockPacketType, VersionedPacket,
};
use crate::types::{ParticleType, ProtocolError, VarIntRead, VarIntWrite};

/// Type and empty name of a root compound
const ROOT: &[u8] = &[0x0a, 0x00];

/// Packet ID: 124
///
/// Triggers generic level events with NBT data payload.
/// The tag field contains event-specific data in NBT format.
///
/// ## Version History
/// - v361: First introduced
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelEventGenericPacket.java
#[derive(Debug, Clone, Default, PartialEq)]
pub struct LevelEventGenericPacket {
    /// Event type ID (see level_events module for common values)
    pub event_type: i32,
    /// NBT data payload. The structure depends on the event type
    pub tag: HashMap<String, Value>,
}

impl LevelEventGenericPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 124;

    /// Create a new LevelEventGenericPacket
    pub fn new(event_type: i32) -> Self {
        Self {
            event_type,
            tag: HashMap::new(),
        }
    }

    /// Create with NBT tag data
    pub fn with_tag(mut self, tag: HashMap<String, Value>) -> Self {
        self.tag = tag;
        self
    }

    /// Creates a generic level event with a particle type resolved through
    /// Cloudburst's versioned `PARTICLE_TYPES` map.
    pub fn particle_type(
        particle_type: ParticleType,
        version: i32,
    ) -> Result<Self, ProtocolError> {
        let particle_id = particle_type.id(version).ok_or_else(|| {
            ProtocolError::SerializeError(format!(
                "particle type {particle_type:?} is unavailable in Bedrock protocol {version}"
            ))
        })?;
        Ok(Self::new(LEVEL_EVENT_PARTICLE_TYPE + particle_id))
    }

    /// Resolves this generic event as a particle type for the specified
    /// Bedrock protocol version, if it belongs to that type-map branch.
    pub fn particle_type_for_version(&self, version: i32) -> Option<ParticleType> {
        self.event_type
            .checked_sub(LEVEL_EVENT_PARTICLE_TYPE)
            .and_then(|particle_id| ParticleType::from_id(version, particle_id))
    }
}

impl BedrockPacket for LevelEventGenericPacket {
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

impl VersionedPacket for LevelEventGenericPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Event type as VarInt
        buf.write_var_int(self.event_type);

        // Java's `writeTagValue` writes the value alone, without the type and name of the root
        let tag = nbtx::to_net_bytes(&Value::Compound(self.tag.clone()))
            .map_err(|e| ProtocolError::SerializeError(e.to_string()))?;
        buf.extend_from_slice(&tag[ROOT.len()..]);
        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        let event_type = buf.read_var_int()?;

        let tag = [ROOT, buf].concat();
        buf.clear();
        let Value::Compound(tag) = nbtx::from_net_bytes(&mut tag.as_slice())
            .map_err(|e| ProtocolError::DeserializeError(e.to_string()))?
        else {
            return Err(ProtocolError::DeserializeError("the tag is not a compound".to_string()));
        };
        Ok(Self { event_type, tag })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_empty_tag() {
        let packet = LevelEventGenericPacket::new(1000);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 361).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = LevelEventGenericPacket::deserialize(&mut read_buf, 361).unwrap();

        assert_eq!(decoded.event_type, 1000);
        assert!(decoded.tag.is_empty());
    }

    #[test]
    fn the_tag_has_no_root_type_and_name() {
        let tag = HashMap::from([("x".to_string(), Value::Int(-3))]);
        let packet = LevelEventGenericPacket::new(2000).with_tag(tag);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 361).unwrap();
        assert_eq!(buf[2..], [0x03, 0x01, b'x', 0x05, 0x00]);

        let decoded = LevelEventGenericPacket::deserialize(&mut buf.freeze(), 361).unwrap();
        assert_eq!(decoded, packet);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(LevelEventGenericPacket::PACKET_ID, 124);
        assert_eq!(LevelEventGenericPacket::packet_id(), 124);
    }

    #[test]
    fn particle_type_map_has_the_v975_sulfur_cube_boundary() {
        assert!(LevelEventGenericPacket::particle_type(ParticleType::SulfurCube, 924).is_err());

        let packet = LevelEventGenericPacket::particle_type(ParticleType::SulfurCube, 975).unwrap();
        assert_eq!(packet.event_type, LEVEL_EVENT_PARTICLE_TYPE + 101);
        assert_eq!(packet.particle_type_for_version(924), None);
        assert_eq!(
            packet.particle_type_for_version(975),
            Some(ParticleType::SulfurCube)
        );

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 975).unwrap();
        let mut read_buf = buf.freeze();
        let decoded = LevelEventGenericPacket::deserialize(&mut read_buf, 975).unwrap();
        assert_eq!(
            decoded.particle_type_for_version(975),
            Some(ParticleType::SulfurCube)
        );
    }
}
