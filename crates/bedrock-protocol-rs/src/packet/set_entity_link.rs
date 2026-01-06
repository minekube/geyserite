//! Set entity link packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/SetEntityLinkPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/SetEntityLinkPacket.java
//!
//! Packet ID: 41

use bytes::{Buf, BufMut, Bytes, BytesMut};
use crate::packet::VersionedPacket;
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Entity link type
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/entity/EntityLinkData.java
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
#[repr(u8)]
pub enum EntityLinkType {
    /// Remove the link
    #[default]
    Remove = 0,
    /// Entity is riding another entity
    Rider = 1,
    /// Entity is a passenger (multi-seat vehicles)
    Passenger = 2,
}

impl EntityLinkType {
    /// Convert from u8
    pub fn from_u8(value: u8) -> Option<Self> {
        match value {
            0 => Some(Self::Remove),
            1 => Some(Self::Rider),
            2 => Some(Self::Passenger),
            _ => None,
        }
    }
}

/// Entity link data
///
/// Represents a link between two entities (e.g., player riding a horse).
///
/// Ported from: org/cloudburstmc/protocol/bedrock/data/entity/EntityLinkData.java
#[derive(Debug, Clone, Default)]
pub struct EntityLinkData {
    /// The unique entity ID of the "from" entity (the vehicle/mount)
    pub from: i64,

    /// The unique entity ID of the "to" entity (the rider/passenger)
    pub to: i64,

    /// The type of link
    pub link_type: EntityLinkType,

    /// Whether the link should be applied immediately
    pub immediate: bool,

    /// Whether the rider initiated the link (v486+)
    pub rider_initiated: bool,

    /// Angular velocity of the vehicle (v712+)
    pub vehicle_angular_velocity: f32,
}

impl EntityLinkData {
    /// Create a new entity link
    pub fn new(from: i64, to: i64, link_type: EntityLinkType) -> Self {
        Self {
            from,
            to,
            link_type,
            immediate: false,
            rider_initiated: false,
            vehicle_angular_velocity: 0.0,
        }
    }

    /// Serialize this entity link for a specific protocol version
    pub fn serialize(&self, buf: &mut BytesMut, version: i32) {
        // from and to as signed VarLong (zigzag encoded)
        buf.write_var_long(self.from);
        buf.write_var_long(self.to);

        // Link type as byte
        buf.put_u8(self.link_type as u8);

        // Immediate flag
        buf.put_u8(if self.immediate { 1 } else { 0 });

        // rider_initiated added in v486
        if version >= 486 {
            buf.put_u8(if self.rider_initiated { 1 } else { 0 });
        }

        // vehicle_angular_velocity added in v712
        if version >= 712 {
            buf.put_f32_le(self.vehicle_angular_velocity);
        }
    }

    /// Deserialize this entity link from a specific protocol version
    pub fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let from = buf.read_var_long()?;
        let to = buf.read_var_long()?;

        if buf.remaining() < 2 {
            return Err(ProtocolError::BufferUnderflow);
        }
        let link_type_byte = buf.get_u8();
        let link_type = EntityLinkType::from_u8(link_type_byte)
            .ok_or(ProtocolError::InvalidEnumValue(link_type_byte as i32))?;

        let immediate = buf.get_u8() != 0;

        // rider_initiated added in v486
        let rider_initiated = if version >= 486 {
            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_u8() != 0
        } else {
            false
        };

        // vehicle_angular_velocity added in v712
        let vehicle_angular_velocity = if version >= 712 {
            if buf.remaining() < 4 {
                return Err(ProtocolError::BufferUnderflow);
            }
            buf.get_f32_le()
        } else {
            0.0
        };

        Ok(Self {
            from,
            to,
            link_type,
            immediate,
            rider_initiated,
            vehicle_angular_velocity,
        })
    }
}

/// Packet ID: 41
///
/// Sent by the server to create or remove a link between two entities.
/// Used for mounting, riding, and leashing entities.
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/SetEntityLinkPacket.java
#[derive(Debug, Clone, Default)]
pub struct SetEntityLinkPacket {
    /// The entity link data
    pub entity_link: EntityLinkData,
}

impl SetEntityLinkPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 41;

    /// Create a new SetEntityLinkPacket
    pub fn new(entity_link: EntityLinkData) -> Self {
        Self { entity_link }
    }

    /// Create a link between two entities
    pub fn link(from: i64, to: i64, link_type: EntityLinkType) -> Self {
        Self {
            entity_link: EntityLinkData::new(from, to, link_type),
        }
    }

    /// Create a remove link packet
    pub fn remove(from: i64, to: i64) -> Self {
        Self::link(from, to, EntityLinkType::Remove)
    }
}

impl VersionedPacket for SetEntityLinkPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        self.entity_link.serialize(buf, version);
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let entity_link = EntityLinkData::deserialize(buf, version)?;
        Ok(Self { entity_link })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_set_entity_link_roundtrip_v291() {
        let original = SetEntityLinkPacket::link(12345, 67890, EntityLinkType::Rider);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetEntityLinkPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.entity_link.from, 12345);
        assert_eq!(decoded.entity_link.to, 67890);
        assert_eq!(decoded.entity_link.link_type, EntityLinkType::Rider);
        assert!(!decoded.entity_link.immediate);
        assert!(!decoded.entity_link.rider_initiated);
        assert_eq!(decoded.entity_link.vehicle_angular_velocity, 0.0);
    }

    #[test]
    fn test_set_entity_link_roundtrip_v486() {
        let mut original = SetEntityLinkPacket::link(100, 200, EntityLinkType::Passenger);
        original.entity_link.immediate = true;
        original.entity_link.rider_initiated = true;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 486).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetEntityLinkPacket::deserialize(&mut read_buf, 486).unwrap();

        assert_eq!(decoded.entity_link.from, 100);
        assert_eq!(decoded.entity_link.to, 200);
        assert_eq!(decoded.entity_link.link_type, EntityLinkType::Passenger);
        assert!(decoded.entity_link.immediate);
        assert!(decoded.entity_link.rider_initiated);
    }

    #[test]
    fn test_set_entity_link_roundtrip_v712() {
        let mut original = SetEntityLinkPacket::link(-50, -100, EntityLinkType::Rider);
        original.entity_link.rider_initiated = true;
        original.entity_link.vehicle_angular_velocity = 1.5;

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = SetEntityLinkPacket::deserialize(&mut read_buf, 712).unwrap();

        assert_eq!(decoded.entity_link.from, -50);
        assert_eq!(decoded.entity_link.to, -100);
        assert!(decoded.entity_link.rider_initiated);
        assert_eq!(decoded.entity_link.vehicle_angular_velocity, 1.5);
    }

    #[test]
    fn test_remove_link() {
        let packet = SetEntityLinkPacket::remove(1, 2);
        assert_eq!(packet.entity_link.link_type, EntityLinkType::Remove);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(SetEntityLinkPacket::packet_id(), 41);
        assert_eq!(SetEntityLinkPacket::PACKET_ID, 41);
    }
}
