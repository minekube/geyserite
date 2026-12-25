//! An event in the world with NBT for the details
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/LevelEventGenericPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/LevelEventGenericPacket.java

use std::collections::HashMap;

use bytes::{BufMut, Bytes, BytesMut};
use nbtx::Value;

use super::level_event::LEVEL_EVENT_PARTICLE_TYPE;
use crate::types::nbt::read_network_nbt_value_raw;
use crate::types::{ParticleType, ProtocolError, ProtocolResult};
use crate::wire::{prelude::*, Codec};

#[derive(Debug, Clone, Default, PartialEq, BedrockPacket)]
#[packet(id = 124, internal = true)]
pub struct LevelEventGenericPacket {
    pub event_type: i32,
    #[wire(super::level_event_generic::TagValue)]
    pub tag: HashMap<String, Value>,
}

/// The type and the empty name of a compound
const HEADER: [u8; 2] = [10, 0];

/// `writeTagValue`: the compound goes out without its type and name.
pub(super) struct TagValue;
impl Codec<HashMap<String, Value>> for TagValue {
    fn write(tag: &HashMap<String, Value>, buf: &mut BytesMut, _: i32) -> ProtocolResult<()> {
        let tag = nbtx::to_net_bytes(&Value::Compound(tag.clone()))
            .map_err(|error| ProtocolError::SerializeError(error.to_string()))?;
        buf.put_slice(&tag[HEADER.len()..]);
        Ok(())
    }
    fn read(buf: &mut Bytes, _: i32) -> ProtocolResult<HashMap<String, Value>> {
        let tag = [&HEADER[..], &read_network_nbt_value_raw(buf)?].concat();
        match nbtx::from_net_bytes(&mut tag.as_slice()) {
            Ok(Value::Compound(tag)) => Ok(tag),
            Ok(_) => Err(ProtocolError::DeserializeError("the tag is not a compound".into())),
            Err(error) => Err(ProtocolError::DeserializeError(error.to_string())),
        }
    }
}

impl LevelEventGenericPacket {
    pub fn new(event_type: i32) -> Self {
        Self { event_type, tag: HashMap::new() }
    }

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::packet::VersionedPacket;

    #[test]
    fn the_tag_has_no_type_and_no_name() {
        let tag = HashMap::from([("x".to_string(), Value::Int(-5))]);
        let packet = LevelEventGenericPacket::new(2037).with_tag(tag);
        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 2169).unwrap();
        assert_eq!(&buf[..], [0xea, 0x1f, 3, 1, b'x', 9, 0]);
        assert_eq!(LevelEventGenericPacket::deserialize(&mut buf.freeze(), 2169).unwrap(), packet);

        let mut buf = BytesMut::new();
        LevelEventGenericPacket::new(1).serialize(&mut buf, 2169).unwrap();
        assert_eq!(&buf[..], [2, 0]);
    }

    #[test]
    fn a_particle_has_the_id_of_the_version() {
        assert!(LevelEventGenericPacket::particle_type(ParticleType::SulfurCube, 924).is_err());
        let packet = LevelEventGenericPacket::particle_type(ParticleType::SulfurCube, 975).unwrap();
        assert_eq!(packet.particle_type_for_version(924), None);
        assert_eq!(packet.particle_type_for_version(975), Some(ParticleType::SulfurCube));
    }
}
