//! Update block packet
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateBlockPacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/UpdateBlockPacket.java
//!
//! Serializer: org/cloudburstmc/protocol/bedrock/codec/v291/serializer/UpdateBlockSerializer_v291.java
//!
//! Packet ID: 21
//!
//! Tier 2 packet: Uses block position serialization and bitflags.

use bytes::{Bytes, BytesMut};
use std::collections::HashSet;

use crate::packet::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Block update flags
///
/// These flags control how block updates are processed by the client.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum UpdateBlockFlag {
    /// Update neighboring blocks
    Neighbors = 0,
    /// Network update (send to clients)
    Network = 1,
    /// Don't render the block change animation
    NoGraphic = 2,
    /// Unused flag
    Unused = 3,
    /// Prioritize this update
    Priority = 4,
}

impl UpdateBlockFlag {
    /// Get the bit value for this flag
    pub fn bit(&self) -> u32 {
        1 << (*self as u8)
    }

    /// Convert from ordinal to flag
    fn from_ordinal(ordinal: u8) -> Option<Self> {
        match ordinal {
            0 => Some(Self::Neighbors),
            1 => Some(Self::Network),
            2 => Some(Self::NoGraphic),
            3 => Some(Self::Unused),
            4 => Some(Self::Priority),
            _ => None,
        }
    }
}

/// Packet ID: 21
///
/// Sent to update a single block in the world.
///
/// ## Common Flag Combinations
/// - `FLAG_ALL` = Neighbors | Network (most common)
/// - `FLAG_ALL_PRIORITY` = Neighbors | Network | Priority
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/UpdateBlockPacket.java
#[derive(Debug, Clone, Default)]
pub struct UpdateBlockPacket {
    /// Block position (x: signed, y: unsigned, z: signed)
    pub block_position_x: i32,
    pub block_position_y: i32,
    pub block_position_z: i32,

    /// Block definition runtime ID (from block palette)
    pub definition_runtime_id: u32,

    /// Update flags
    pub flags: HashSet<UpdateBlockFlag>,

    /// Data layer (0 = normal blocks, 1 = water layer for waterlogging)
    pub data_layer: u32,
}

impl UpdateBlockPacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 21;

    /// Create a new UpdateBlockPacket
    pub fn new(x: i32, y: i32, z: i32, runtime_id: u32) -> Self {
        let mut flags = HashSet::new();
        flags.insert(UpdateBlockFlag::Neighbors);
        flags.insert(UpdateBlockFlag::Network);

        Self {
            block_position_x: x,
            block_position_y: y,
            block_position_z: z,
            definition_runtime_id: runtime_id,
            flags,
            data_layer: 0,
        }
    }

    /// Create with FLAG_ALL (Neighbors | Network)
    pub fn with_flag_all(x: i32, y: i32, z: i32, runtime_id: u32) -> Self {
        Self::new(x, y, z, runtime_id)
    }

    /// Create with FLAG_ALL_PRIORITY (Neighbors | Network | Priority)
    pub fn with_flag_all_priority(x: i32, y: i32, z: i32, runtime_id: u32) -> Self {
        let mut packet = Self::new(x, y, z, runtime_id);
        packet.flags.insert(UpdateBlockFlag::Priority);
        packet
    }

    /// Create for waterlogged block (layer 1)
    pub fn waterlog(x: i32, y: i32, z: i32, water_runtime_id: u32) -> Self {
        Self {
            block_position_x: x,
            block_position_y: y,
            block_position_z: z,
            definition_runtime_id: water_runtime_id,
            flags: {
                let mut flags = HashSet::new();
                flags.insert(UpdateBlockFlag::Neighbors);
                flags.insert(UpdateBlockFlag::Network);
                flags
            },
            data_layer: 1, // Layer 1 is the waterlog layer
        }
    }

    fn flags_to_bits(&self) -> u32 {
        let mut bits: u32 = 0;
        for flag in &self.flags {
            bits |= flag.bit();
        }
        bits
    }

    fn flags_from_bits(bits: u32) -> HashSet<UpdateBlockFlag> {
        let mut flags = HashSet::new();
        for i in 0..5 {
            if bits & (1 << i) != 0 {
                if let Some(flag) = UpdateBlockFlag::from_ordinal(i) {
                    flags.insert(flag);
                }
            }
        }
        flags
    }
}

impl BedrockPacket for UpdateBlockPacket {
    fn packet_type(&self) -> BedrockPacketType {
        BedrockPacketType::UpdateBlock
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }
}

impl VersionedPacket for UpdateBlockPacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn serialize(&self, buf: &mut BytesMut, _: i32) -> Result<(), ProtocolError> {
        // Block position (x: signed VarInt, y: unsigned VarInt, z: signed VarInt)
        buf.write_var_int(self.block_position_x);
        buf.write_unsigned_var_int(self.block_position_y as u32);
        buf.write_var_int(self.block_position_z);

        // Block runtime ID
        buf.write_unsigned_var_int(self.definition_runtime_id);

        // Flags as bitfield
        buf.write_unsigned_var_int(self.flags_to_bits());

        // Data layer
        buf.write_unsigned_var_int(self.data_layer);

        Ok(())
    }

    // Version parameter unused: packet format is consistent across all protocol versions
    fn deserialize(buf: &mut Bytes, _: i32) -> Result<Self, ProtocolError> {
        // Block position
        let block_position_x = buf.read_var_int()?;
        let block_position_y = buf.read_unsigned_var_int()? as i32;
        let block_position_z = buf.read_var_int()?;

        // Block runtime ID
        let definition_runtime_id = buf.read_unsigned_var_int()?;

        // Flags
        let flag_bits = buf.read_unsigned_var_int()?;
        let flags = Self::flags_from_bits(flag_bits);

        // Data layer
        let data_layer = buf.read_unsigned_var_int()?;

        Ok(Self {
            block_position_x,
            block_position_y,
            block_position_z,
            definition_runtime_id,
            flags,
            data_layer,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_basic() {
        let original = UpdateBlockPacket::new(100, 64, -200, 123);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateBlockPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.block_position_x, 100);
        assert_eq!(decoded.block_position_y, 64);
        assert_eq!(decoded.block_position_z, -200);
        assert_eq!(decoded.definition_runtime_id, 123);
        assert!(decoded.flags.contains(&UpdateBlockFlag::Neighbors));
        assert!(decoded.flags.contains(&UpdateBlockFlag::Network));
        assert_eq!(decoded.data_layer, 0);
    }

    #[test]
    fn test_roundtrip_priority() {
        let original = UpdateBlockPacket::with_flag_all_priority(0, 100, 0, 456);

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateBlockPacket::deserialize(&mut read_buf, 291).unwrap();

        assert!(decoded.flags.contains(&UpdateBlockFlag::Neighbors));
        assert!(decoded.flags.contains(&UpdateBlockFlag::Network));
        assert!(decoded.flags.contains(&UpdateBlockFlag::Priority));
    }

    #[test]
    fn test_roundtrip_waterlog() {
        let original = UpdateBlockPacket::waterlog(10, 50, 20, 9); // Water runtime ID

        let mut buf = BytesMut::new();
        original.serialize(&mut buf, 291).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = UpdateBlockPacket::deserialize(&mut read_buf, 291).unwrap();

        assert_eq!(decoded.data_layer, 1);
        assert_eq!(decoded.definition_runtime_id, 9);
    }

    #[test]
    fn test_flag_bits() {
        let mut flags = HashSet::new();
        flags.insert(UpdateBlockFlag::Neighbors);
        flags.insert(UpdateBlockFlag::Network);
        flags.insert(UpdateBlockFlag::Priority);

        let packet = UpdateBlockPacket {
            block_position_x: 0,
            block_position_y: 0,
            block_position_z: 0,
            definition_runtime_id: 0,
            flags,
            data_layer: 0,
        };

        let bits = packet.flags_to_bits();
        assert_eq!(bits, 0b10011); // Priority(4) | Network(1) | Neighbors(0)
    }
}
