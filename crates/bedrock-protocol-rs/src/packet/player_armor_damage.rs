//! Player armor damage packet
//!
//! Sends armor damage values to the client.
//!
//! Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerArmorDamagePacket.java
//! Link: https://github.com/CloudburstMC/Protocol/blob/3.0/bedrock-codec/src/main/java/org/cloudburstmc/protocol/bedrock/packet/PlayerArmorDamagePacket.java
//!
//! Serializers: v407, v712 (added BODY), v844 (changed format)
//!
//! Packet ID: 38

use bytes::{Buf, BufMut, Bytes, BytesMut};
use std::any::Any;
use std::collections::HashSet;

use super::{BedrockPacket, BedrockPacketType, VersionedPacket};
use crate::types::{ProtocolError, VarIntRead, VarIntWrite};

/// Armor damage flags indicating which armor slots have damage
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(u8)]
pub enum PlayerArmorDamageFlag {
    Helmet = 0,
    Chestplate = 1,
    Leggings = 2,
    Boots = 3,
    /// Added in v712
    Body = 4,
}

impl PlayerArmorDamageFlag {
    /// Get flag from ordinal
    pub fn from_ordinal(ordinal: u8) -> Option<Self> {
        match ordinal {
            0 => Some(Self::Helmet),
            1 => Some(Self::Chestplate),
            2 => Some(Self::Leggings),
            3 => Some(Self::Boots),
            4 => Some(Self::Body),
            _ => None,
        }
    }

    /// Get ordinal of the flag
    pub fn ordinal(&self) -> u8 {
        *self as u8
    }
}

/// Packet ID: 38
///
/// Sends armor damage values to the client.
///
/// ## Version History
/// - v407: Initial version with 4 armor slots (Helmet, Chestplate, Leggings, Boots)
/// - v712: Added BODY slot (5th slot)
/// - v844: Changed format to array of (flag ordinal, damage) pairs
///
/// Ported from: org/cloudburstmc/protocol/bedrock/packet/PlayerArmorDamagePacket.java
#[derive(Debug, Clone, Default)]
pub struct PlayerArmorDamagePacket {
    /// Set of flags indicating which armor slots have damage
    pub flags: HashSet<PlayerArmorDamageFlag>,
    /// Damage values for each armor slot (indexed by flag ordinal)
    pub damage: [i32; 5],
}

impl PlayerArmorDamagePacket {
    /// Packet ID constant
    pub const PACKET_ID: u32 = 38;

    /// Create a new empty PlayerArmorDamagePacket
    pub fn new() -> Self {
        Self::default()
    }

    /// Set damage for a specific armor slot
    pub fn set_damage(&mut self, flag: PlayerArmorDamageFlag, damage: i32) {
        self.flags.insert(flag);
        self.damage[flag.ordinal() as usize] = damage;
    }

    /// Get the maximum flag index for a given version
    fn max_flag_index(version: i32) -> u8 {
        if version >= 712 {
            4 // BODY added in v712
        } else {
            3 // Original 4 slots
        }
    }
}

impl BedrockPacket for PlayerArmorDamagePacket {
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

impl VersionedPacket for PlayerArmorDamagePacket {
    fn packet_id() -> u32 {
        Self::PACKET_ID
    }

    fn serialize(&self, buf: &mut BytesMut, version: i32) -> Result<(), ProtocolError> {
        if version >= 844 {
            // v844+: Array format - write array of (ordinal, damage) pairs
            buf.write_unsigned_var_int(self.flags.len() as u32);
            for flag in &self.flags {
                buf.write_var_int(flag.ordinal() as i32);
                buf.put_i16_le(self.damage[flag.ordinal() as usize] as i16);
            }
        } else {
            // v407-v843: Bitfield format
            let max_index = Self::max_flag_index(version);

            // Write flags as byte bitmask
            let mut flags_byte = 0u8;
            for flag in &self.flags {
                let ordinal = flag.ordinal();
                if ordinal <= max_index {
                    flags_byte |= 1 << ordinal;
                }
            }
            buf.put_u8(flags_byte);

            // Write damage values in ordinal order (not HashSet order!)
            for i in 0..=max_index {
                if (flags_byte & (1 << i)) != 0 {
                    buf.write_var_int(self.damage[i as usize]);
                }
            }
        }
        Ok(())
    }

    fn deserialize(buf: &mut Bytes, version: i32) -> Result<Self, ProtocolError> {
        let mut packet = Self::default();

        if version >= 844 {
            // v844+: Array format
            let count = buf.read_unsigned_var_int()? as usize;
            for _ in 0..count {
                let ordinal = buf.read_var_int()? as u8;
                if buf.remaining() < 2 {
                    return Err(ProtocolError::BufferUnderflow);
                }
                let damage = buf.get_i16_le() as i32;

                if let Some(flag) = PlayerArmorDamageFlag::from_ordinal(ordinal) {
                    packet.flags.insert(flag);
                    packet.damage[ordinal as usize] = damage;
                }
            }
        } else {
            // v407-v843: Bitfield format
            let max_index = Self::max_flag_index(version);

            if buf.remaining() < 1 {
                return Err(ProtocolError::BufferUnderflow);
            }
            let flags_byte = buf.get_u8();

            for i in 0..=max_index {
                if (flags_byte & (1 << i)) != 0 {
                    if let Some(flag) = PlayerArmorDamageFlag::from_ordinal(i) {
                        packet.flags.insert(flag);
                        packet.damage[i as usize] = buf.read_var_int()?;
                    }
                }
            }
        }

        Ok(packet)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_roundtrip_v407_empty() {
        let packet = PlayerArmorDamagePacket::new();

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerArmorDamagePacket::deserialize(&mut read_buf, 407).unwrap();

        assert!(decoded.flags.is_empty());
    }

    #[test]
    fn test_roundtrip_v407_with_damage() {
        let mut packet = PlayerArmorDamagePacket::new();
        packet.set_damage(PlayerArmorDamageFlag::Helmet, 10);
        packet.set_damage(PlayerArmorDamageFlag::Boots, 5);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 407).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerArmorDamagePacket::deserialize(&mut read_buf, 407).unwrap();

        assert!(decoded.flags.contains(&PlayerArmorDamageFlag::Helmet));
        assert!(decoded.flags.contains(&PlayerArmorDamageFlag::Boots));
        assert_eq!(decoded.damage[0], 10);
        assert_eq!(decoded.damage[3], 5);
    }

    #[test]
    fn test_roundtrip_v712_with_body() {
        let mut packet = PlayerArmorDamagePacket::new();
        packet.set_damage(PlayerArmorDamageFlag::Body, 15);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 712).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerArmorDamagePacket::deserialize(&mut read_buf, 712).unwrap();

        assert!(decoded.flags.contains(&PlayerArmorDamageFlag::Body));
        assert_eq!(decoded.damage[4], 15);
    }

    #[test]
    fn test_roundtrip_v844_new_format() {
        let mut packet = PlayerArmorDamagePacket::new();
        packet.set_damage(PlayerArmorDamageFlag::Chestplate, 25);
        packet.set_damage(PlayerArmorDamageFlag::Leggings, 12);

        let mut buf = BytesMut::new();
        packet.serialize(&mut buf, 844).unwrap();

        let mut read_buf = buf.freeze();
        let decoded = PlayerArmorDamagePacket::deserialize(&mut read_buf, 844).unwrap();

        assert!(decoded.flags.contains(&PlayerArmorDamageFlag::Chestplate));
        assert!(decoded.flags.contains(&PlayerArmorDamageFlag::Leggings));
        assert_eq!(decoded.damage[1], 25);
        assert_eq!(decoded.damage[2], 12);
    }

    #[test]
    fn test_packet_id() {
        assert_eq!(PlayerArmorDamagePacket::PACKET_ID, 38);
        assert_eq!(PlayerArmorDamagePacket::packet_id(), 38);
    }
}
